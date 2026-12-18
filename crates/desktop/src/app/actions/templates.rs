//! Issue templates: apply one to the create modal's draft, create from one, and edit, save,
//! duplicate and delete them (the create modal doubles as the editor).
//! Owns: `impl Tracklet` methods for this concern. Entry points: templates_for,
//! open_create_from_template, apply_template, open_template_editor, save_template,
//! duplicate_template, delete_template, sub_issue_ops.
use super::issue_ops::IssueDraft;
use crate::app::{
    AppliedTemplate, CreateState, Opt, Overlay, PaletteCmd, PickerKind, TemplateEdit, Tracklet,
    focus_input,
};
use crate::data::{SettingsPage, View, templates};
use crate::i18n;
use gpui::{AppContext as _, Context, Window};
use model::Entity as _;
use model::*;
use protocol::Op;
use sync_client::runtime::now_ms;
use ui::{TextInput, TextInputEvent};
use uuid::Uuid;
use web_time::Instant;

/// What the editor holds, trimmed to what fits the template's scope.
struct Fieldset(IssueTemplate);

impl Tracklet {
    /// Templates in menu order, `team`'s first; with `only_team`, only those that fit it.
    pub(crate) fn templates_for(&self, team: Option<Uuid>, only_team: bool) -> Vec<IssueTemplate> {
        self.sync.read(|c| templates(&c.pool, team, only_team))
    }

    /// Rows of the template picker: in the create modal those that fit the draft's team (after
    /// "No template"), elsewhere all of them.
    pub(in crate::app) fn template_opts(&self, for_create: bool) -> Vec<Opt> {
        let draft = self.create.as_ref().filter(|_| for_create);
        let team = draft.map(|c| c.team).or_else(|| self.current_team());
        let applied = draft.and_then(|c| c.applied.as_ref()).map(|a| a.id);
        let found = self.templates_for(team, for_create);
        let none = (for_create && !found.is_empty()).then(|| Opt {
            label: i18n::t(i18n::MAC_APP_NO_TEMPLATE).into(),
            value: Value::Null,
            kind: -1,
            color: None,
            active: applied.is_none(),
            toggle: None,
        });
        let rows = found.into_iter().map(|t| {
            let owner = t.team_id.and_then(|t| self.lookup.team(t));
            Opt {
                label: match owner {
                    Some(team) => format!("{}  ·  {}", t.name, team.key),
                    None => t.name.clone(),
                },
                value: Value::Id(t.id),
                kind: -1,
                color: None,
                active: applied == Some(t.id),
                toggle: None,
            }
        });
        none.into_iter().chain(rows).collect()
    }

    /// Rows of the picker choosing whom a new template belongs to.
    pub(in crate::app) fn template_scope_opts(&self) -> Vec<Opt> {
        let chosen = self.create.as_ref().map(|c| c.team).unwrap_or_default();
        let row = |label: String, value: Value, active: bool| Opt {
            label,
            value,
            kind: -1,
            color: None,
            active,
            toggle: None,
        };
        let workspace = row(
            i18n::t(i18n::MAC_APP_WORKSPACE).into(),
            Value::Null,
            chosen.is_nil(),
        );
        let teams = self.lookup.teams.iter().map(|t| {
            let label = format!("{}  {}", t.key, t.name);
            row(label, Value::Id(t.id), chosen == t.id)
        });
        std::iter::once(workspace).chain(teams).collect()
    }

    /// Palette entries: create from a template (by name or through the picker), write one, and
    /// the settings page. Nothing but the last two until a template exists.
    pub(in crate::app) fn template_palette_items(
        &self,
        act: &mut impl FnMut(&str, &str, PaletteCmd),
    ) {
        let all = self.templates_for(self.current_team(), false);
        if !all.is_empty() {
            act(
                i18n::t(i18n::MAC_APP_NEW_ISSUE_FROM_TEMPLATE),
                "⌥C",
                PaletteCmd::Pick(PickerKind::Template),
            );
            for t in all {
                act(
                    &i18n::fill(i18n::t(i18n::MAC_APP_FROM_TEMPLATE), "name", &t.name),
                    "",
                    PaletteCmd::FromTemplate(t.id),
                );
            }
        }
        act(
            i18n::t(i18n::MAC_APP_NEW_ISSUE_TEMPLATE),
            "",
            PaletteCmd::NewTemplate,
        );
        act(
            i18n::t(i18n::MAC_APP_MANAGE_ISSUE_TEMPLATES),
            "",
            PaletteCmd::Goto(View::Settings(SettingsPage::Templates)),
        );
    }

    pub(crate) fn template(&self, id: Uuid) -> Option<IssueTemplate> {
        self.sync.read(|c| {
            c.pool
                .get(ModelKind::IssueTemplate, id)
                .and_then(Row::to_entity)
        })
    }

    /// Open the create modal filled from template `id`.
    pub fn open_create_from_template(
        &mut self,
        id: Uuid,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_create(None, window, cx);
        self.apply_template(Some(id), cx);
    }

    /// Fill the draft from template `id`, or take the applied one off (`None`). Properties follow
    /// the template; text the user typed is kept.
    pub fn apply_template(&mut self, id: Option<Uuid>, cx: &mut Context<Self>) {
        let template = id.and_then(|id| self.template(id));
        let mine = matches!(self.view, View::MyIssues).then_some(self.me);
        let current = self.current_team();
        let lookup = self.lookup.clone();
        let Some(c) = self.create.as_mut().filter(|c| c.template.is_none()) else {
            return;
        };
        // A team template moves the draft to its team; a workspace one goes where the user is.
        let team = template
            .as_ref()
            .and_then(|t| t.team_id)
            .filter(|t| lookup.team(*t).is_some())
            .or(current)
            .unwrap_or(c.team);
        if team != c.team {
            c.team = team;
            c.parent = None;
        }
        let before = c.applied.take();
        let text = |pick: fn(&AppliedTemplate) -> &str| {
            before.as_ref().map(pick).unwrap_or_default().to_string()
        };
        let fill = [
            (c.title.clone(), text(|a| &a.title)),
            (c.desc.clone(), text(|a| &a.description)),
            (c.sub_issues.clone(), text(|a| &a.sub_issues)),
        ];
        let values = template.as_ref().map_or_else(Default::default, |t| {
            [t.title.clone(), t.description.clone(), t.sub_issues.clone()]
        });
        let mut filled: [String; 3] = Default::default();
        for (i, ((input, old), new)) in fill.into_iter().zip(values).enumerate() {
            let now = input.read(cx).text().to_string();
            if now.is_empty() || now == old {
                input.update(cx, |input, cx| input.set_text(&new, cx));
                filled[i] = new;
            }
        }
        let t = template.as_ref();
        c.state = t
            .and_then(|t| t.state_id)
            .filter(|s| lookup.states.get(s).is_some_and(|s| s.team == team));
        c.priority = t.map_or(0, |t| t.priority);
        c.assignee = t.and_then(|t| t.assignee_id).or(mine);
        c.labels = t.map_or_else(Vec::new, |t| {
            let fits = t.label_ids.iter().copied();
            fits.filter(|l| lookup.label_fits(*l, team)).collect()
        });
        c.project = t.and_then(|t| t.project_id);
        c.estimate = t.and_then(|t| t.estimate);
        c.applied = template.map(|t| {
            let [title, description, sub_issues] = filled;
            AppliedTemplate {
                id: t.id,
                title,
                description,
                sub_issues,
            }
        });
        cx.notify();
    }

    /// Insert ops of the sub-issues listed in `text` (one title per line) under `parent`.
    pub(in crate::app) fn sub_issue_ops(
        &mut self,
        parent: Uuid,
        team: Uuid,
        project: Option<Uuid>,
        text: &str,
    ) -> Vec<Op> {
        let mut ops = vec![];
        let mut last: Option<String> = None;
        for title in sub_issue_titles(text).take(MAX_SUB_ISSUES) {
            let draft = IssueDraft {
                team,
                title: title.chars().take(MAX_TITLE).collect(),
                parent: Some(parent),
                project,
                ..Default::default()
            };
            let key = fracindex::between(last.as_deref(), None);
            if let Some((_, op)) = self.issue_insert_op(&draft, Some(key.clone())) {
                ops.push(op);
                last = Some(key);
            }
        }
        ops
    }

    /// Open the template editor: on template `id`, or empty for a new template of `team`
    /// (`None` = the workspace).
    pub fn open_template_editor(
        &mut self,
        id: Option<Uuid>,
        team: Option<Uuid>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let existing = id.and_then(|id| self.template(id));
        if id.is_some() && existing.is_none() {
            return;
        }
        let team = existing
            .as_ref()
            .map_or(team, |t| t.team_id)
            .unwrap_or_default();
        let field = |hint: &'static str, multi: bool, cx: &mut Context<Self>| {
            cx.new(|cx| TextInput::new(cx, hint, multi).tab_stop())
        };
        let name = field(i18n::t(i18n::MAC_APP_TEMPLATE_NAME), false, cx);
        let title = field(i18n::t(i18n::MAC_APP_ISSUE_TITLE_OPTIONAL), false, cx);
        let desc = field(
            i18n::t(i18n::MAC_APP_DESCRIPTION_NEW_ISSUES_START_WITH),
            true,
            cx,
        );
        let sub_issues = field(i18n::t(i18n::MAC_APP_SUB_ISSUES_ONE_PER_LINE), true, cx);
        let mut subs = vec![];
        for input in [&name, &title, &desc, &sub_issues] {
            subs.push(cx.subscribe_in(
                input,
                window,
                |this: &mut Self, _, ev: &TextInputEvent, window, cx| match ev {
                    TextInputEvent::Submit => this.save_template(window, cx),
                    TextInputEvent::Cancel => this.close_overlay(window, cx),
                    _ => {}
                },
            ));
        }
        if let Some(t) = &existing {
            for (input, text) in [
                (&name, &t.name),
                (&title, &t.title),
                (&desc, &t.description),
                (&sub_issues, &t.sub_issues),
            ] {
                input.update(cx, |i, cx| i.set_text(text, cx));
            }
        }
        let t = existing.as_ref();
        self.create = Some(CreateState {
            repeat: None,
            draft: None,
            confirm_close: false,
            ask_focus: cx.focus_handle(),
            title,
            desc,
            sub_issues,
            team,
            state: t.and_then(|t| t.state_id),
            priority: t.map_or(0, |t| t.priority),
            assignee: t.and_then(|t| t.assignee_id),
            parent: None,
            project: t.and_then(|t| t.project_id),
            labels: t.map_or_else(Vec::new, |t| t.label_ids.clone()),
            due: None,
            estimate: t.and_then(|t| t.estimate),
            create_more: false,
            files: vec![],
            template: Some(TemplateEdit {
                id,
                name: name.clone(),
            }),
            applied: None,
            _subs: subs,
        });
        self.overlay = Overlay::Create;
        focus_input(&name, window, cx);
        cx.notify();
    }

    fn edited_fields(&self, c: &CreateState, cx: &Context<Self>) -> Option<Fieldset> {
        let edit = c.template.as_ref()?;
        let text = |input: &gpui::Entity<TextInput>| input.read(cx).text().to_string();
        let team = (!c.team.is_nil()).then_some(c.team);
        let labels = c.labels.iter().copied();
        Some(Fieldset(IssueTemplate {
            id: edit.id.unwrap_or_default(),
            team_id: team,
            name: text(&edit.name).trim().to_string(),
            title: text(&c.title).trim().to_string(),
            description: text(&c.desc),
            priority: c.priority,
            state_id: c.state.filter(|s| {
                self.lookup
                    .states
                    .get(s)
                    .is_some_and(|s| Some(s.team) == team)
            }),
            assignee_id: c.assignee,
            label_ids: labels
                .filter(|l| self.lookup.label_fits(*l, c.team))
                .collect(),
            project_id: c.project,
            estimate: c.estimate,
            sub_issues: sub_issue_titles(&text(&c.sub_issues))
                .collect::<Vec<_>>()
                .join("\n"),
            created_at: now_ms(),
        }))
    }

    /// Save what the template editor holds; the modal stays open when it breaks a rule.
    pub fn save_template(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Fieldset(mut t)) = self.create.as_ref().and_then(|c| self.edited_fields(c, cx))
        else {
            return;
        };
        let editing = self.create.as_ref().and_then(|c| c.template.as_ref()?.id);
        if editing.is_none() {
            t.id = self.sync.with_core(|c| c.new_id());
        }
        let broken = if t.name.is_empty() {
            Some(i18n::t(i18n::MAC_APP_GIVE_THE_TEMPLATE_ANAME).to_string())
        } else {
            validate_fields(ModelKind::IssueTemplate, &t.to_fields(), true)
                .err()
                .map(|e| e.to_string())
        };
        if let Some(message) = broken {
            self.toasts.push((message, Instant::now()));
            cx.notify();
            return;
        }
        let op = match editing.and_then(|id| self.template(id)) {
            Some(old) => {
                let old = old.to_fields();
                let mut changed = t.to_fields();
                changed.retain(|k, v| {
                    !matches!(k.as_str(), "id" | "team_id" | "created_at") && old.get(k) != Some(v)
                });
                (!changed.is_empty()).then_some(Op::Update {
                    model: ModelKind::IssueTemplate,
                    id: t.id,
                    fields: changed,
                })
            }
            None if editing.is_some() => {
                self.toasts.push((
                    i18n::t(i18n::MAC_APP_THAT_TEMPLATE_WAS_DELETED).into(),
                    Instant::now(),
                ));
                None
            }
            None => Some(Op::Insert {
                model: ModelKind::IssueTemplate,
                id: t.id,
                fields: t.to_fields(),
            }),
        };
        self.close_overlay(window, cx);
        if let Some(op) = op {
            self.mutate(vec![op], cx);
        }
        cx.notify();
    }

    /// A copy of template `id` named "… copy".
    pub fn duplicate_template(&mut self, id: Uuid, cx: &mut Context<Self>) -> Option<Uuid> {
        let mut t = self.template(id)?;
        t.id = self.sync.with_core(|c| c.new_id());
        let keep = MAX_NAME - " copy".len();
        t.name = format!("{} copy", t.name.chars().take(keep).collect::<String>());
        t.created_at = now_ms();
        self.mutate_with_undo_toast(
            vec![Op::Insert {
                model: ModelKind::IssueTemplate,
                id: t.id,
                fields: t.to_fields(),
            }],
            i18n::t(i18n::MAC_APP_TEMPLATE_DUPLICATED).into(),
            cx,
        );
        Some(t.id)
    }

    /// Delete template `id`; the toast's Undo (or ⌘Z) brings it back.
    pub fn delete_template(&mut self, id: Uuid, cx: &mut Context<Self>) {
        let Some(t) = self.template(id) else { return };
        self.mutate_with_undo_toast(
            vec![Op::Delete {
                model: ModelKind::IssueTemplate,
                id,
            }],
            i18n::fill(i18n::t(i18n::MAC_APP_TEMPLATE_DELETED), "name", &t.name),
            cx,
        );
    }
}
