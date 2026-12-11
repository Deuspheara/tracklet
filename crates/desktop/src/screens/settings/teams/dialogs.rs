//! Create-team dialog and key validation.
//!
//! Owns: `open_team_dialog`, `team_dialog`, `team_create`, `valid_key`.
//! Entry points: `open_team_dialog`.
//! Depends on: `dialogs` of settings.
use super::*;
use crate::i18n;

impl Tracklet {
    /// Open team dialog.
    pub fn open_team_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.settings
            .name
            .input
            .update(cx, |i, cx| i.set_text("", cx));
        self.settings
            .key
            .input
            .update(cx, |i, cx| i.set_text("", cx));
        self.settings.error = None;
        self.settings.dialog = Some(Dialog::Team {
            parent: None,
            inherits: 0,
        });
        focus_input(&self.settings.name.input.clone(), window, cx);
        cx.notify();
    }

    /// Team dialog.
    pub(crate) fn render_team_dialog(
        &mut self,
        parent: Option<Uuid>,
        inherits: i64,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let err = self.settings.error.clone();
        let empty = self.settings.name.input.read(cx).text().trim().is_empty();
        dialog_card(
            440.,
            i18n::t(i18n::MAC_SETTINGS_NEW_TEAM),
            self.render_dialog_close_button(cx),
            cx,
        )
        .child(
            div()
                .p(px(20.))
                .child(
                    div()
                        .mb(px(8.))
                        .text_size(t.text.body)
                        .font_weight(FontWeight(500.))
                        .child(i18n::t(i18n::MAC_SETTINGS_NAME)),
                )
                .child(text_field(
                    "team-name-new",
                    self.settings.name.focused,
                    &self.settings.name.input,
                    None,
                    None,
                    FieldState::default(),
                    None,
                    cx,
                ))
                .child(
                    div()
                        .mt(px(16.))
                        .mb(px(8.))
                        .text_size(t.text.body)
                        .font_weight(FontWeight(500.))
                        .child(i18n::t(i18n::MAC_SETTINGS_KEY)),
                )
                .child(text_field(
                    "team-key-new",
                    self.settings.key.focused,
                    &self.settings.key.input,
                    None,
                    None,
                    FieldState {
                        error: err.is_some(),
                        disabled: false,
                    },
                    None,
                    cx,
                ))
                .children(err.map(|e| field_error(e, cx)))
                .child(
                    div()
                        .mt(px(6.))
                        .text_size(t.text.small)
                        .text_color(t.colors.text_tertiary)
                        .child(i18n::t(i18n::MAC_SETTINGS_ISSUES_ARE_NUMBERED_KEY1_KEY)),
                )
                .child(self.render_team_parent(parent, inherits, cx))
                .child(self.render_dialog_footer(
                    None,
                    i18n::t(i18n::MAC_SETTINGS_CREATE_TEAM),
                    BtnKind::Primary,
                    empty,
                    cx,
                )),
        )
        .into_any_element()
    }

    /// Team create.
    pub(crate) fn create_team(
        &mut self,
        parent: Option<Uuid>,
        inherits: i64,
        cx: &mut Context<Self>,
    ) {
        let name = self.settings.name.input.read(cx).text().trim().to_string();
        let mut key = self
            .settings
            .key
            .input
            .read(cx)
            .text()
            .trim()
            .to_uppercase();
        if name.is_empty() {
            return;
        }
        if key.is_empty() {
            key = name
                .chars()
                .filter(|c| c.is_ascii_alphanumeric())
                .take(3)
                .collect::<String>()
                .to_uppercase();
        }
        if !valid_key(&key) {
            self.settings.error = Some(i18n::t(i18n::MAC_SETTINGS_KEYS_ARE2_TO5_LETTERS).into());
            cx.notify();
            return;
        }
        if self
            .lookup
            .teams
            .iter()
            .any(|x| x.key == key || x.name.eq_ignore_ascii_case(&name))
        {
            self.settings.error =
                Some(i18n::t(i18n::MAC_SETTINGS_ANOTHER_TEAM_ALREADY_USES_THIS_NAME).into());
            cx.notify();
            return;
        }
        let tid = self.sync.with_core(|c| c.new_id());
        let mut ops = vec![Op::Insert {
            model: ModelKind::Team,
            id: tid,
            fields: Team {
                id: tid,
                name,
                key,
                created_at: sync_client::runtime::now_ms(),
            }
            .to_fields(),
        }];
        // Put under its parent before anything is in it: the server then copies what it
        // inherits.
        if parent.is_some() {
            let profile = TeamProfile {
                id: team_profile_id(tid),
                team_id: tid,
                parent_id: parent,
                inherits,
                icon: String::new(),
                color: String::new(),
            };
            ops.push(Op::Insert {
                model: ModelKind::TeamProfile,
                id: profile.id,
                fields: profile.to_fields(),
            });
        }
        let defs = [
            ("Backlog", STATE_BACKLOG, 0x8b8fa3),
            ("Todo", STATE_TODO, 0xc7c9d6),
            ("In Progress", STATE_STARTED, 0xe5a50a),
            ("Done", STATE_DONE, 0x30a46c),
            ("Canceled", STATE_CANCELED, 0x6e6e80),
        ];
        let keys = fracindex::spread(defs.len());
        let own_statuses = parent.is_none() || inherits & INHERIT_STATUSES == 0;
        for (i, (n, k, c)) in defs.iter().enumerate().filter(|_| own_statuses) {
            let sid = self.sync.with_core(|c| c.new_id());
            ops.push(Op::Insert {
                model: ModelKind::WorkflowState,
                id: sid,
                fields: WorkflowState {
                    id: sid,
                    team_id: tid,
                    name: (*n).into(),
                    kind: *k,
                    position: keys[i].clone(),
                    color: hex_string(*c),
                }
                .to_fields(),
            });
        }
        let mid = self.sync.with_core(|c| c.new_id());
        ops.push(Op::Insert {
            model: ModelKind::Membership,
            id: mid,
            fields: Membership {
                id: mid,
                user_id: self.me,
                team_id: Some(tid),
                role: ROLE_MEMBER,
            }
            .to_fields(),
        });
        self.mutate(ops, cx);
        self.settings.dialog = None;
        self.settings.team_sel = Some(tid);
        self.settings_seed(cx);
        self.settings_toast(i18n::t(i18n::MAC_SETTINGS_TEAM_CREATED));
    }

    /// Which team a new one goes under, and what it then takes from it.
    fn render_team_parent(
        &mut self,
        parent: Option<Uuid>,
        inherits: i64,
        cx: &mut Context<Self>,
    ) -> Div {
        let t = theme(cx);
        let l = self.lookup.clone();
        let tops: Vec<&TeamInfo> = l.teams.iter().filter(|t| t.parent.is_none()).collect();
        let pick = move |parent: Option<Uuid>, inherits: i64| Dialog::Team { parent, inherits };
        let choice = |i: usize, label: String, on: bool, next: Dialog, cx: &mut Context<Self>| {
            let key = format!("team-parent-{i}");
            select_chip(key, label, on, cx).on_click(cx.listener(
                move |this, _: &ClickEvent, _, cx| {
                    this.settings.dialog = Some(next.clone());
                    cx.notify();
                },
            ))
        };
        let mut parents = vec![choice(
            0,
            i18n::t(i18n::MAC_SETTINGS_NONE).into(),
            parent.is_none(),
            pick(None, 0),
            cx,
        )];
        for (i, team) in tops.iter().enumerate() {
            let on = parent == Some(team.id);
            // A parent newly chosen gives everything.
            let kept = if parent.is_some() {
                inherits
            } else {
                INHERIT_ALL
            };
            let next = pick(Some(team.id), kept);
            parents.push(choice(i + 1, team.name.clone(), on, next, cx));
        }
        let heading = |text: &'static str| {
            div()
                .mt(px(16.))
                .mb(px(8.))
                .text_size(t.text.body)
                .font_weight(FontWeight(500.))
                .child(text)
        };
        let taken = parent.map(|_| {
            let boxes: Vec<AnyElement> = INHERITABLE
                .iter()
                .enumerate()
                .map(|(i, (bit, name))| {
                    let name = i18n::t(*name);
                    let on = inherits & bit != 0;
                    let next = pick(parent, inherits ^ bit);
                    let key = format!("team-inherit-{i}");
                    div()
                        .id(SharedString::from(key.clone()))
                        .pressable_selected(name, on)
                        .relative()
                        .when(ui::probes_enabled(), |d| d.child(ui::probe(key)))
                        .h(px(28.))
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .cursor_pointer()
                        .hover_bg(t.colors.popover_hover, t.radii.md)
                        .text_size(t.text.body)
                        .child(picker_checkbox(on, cx))
                        .child(name)
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.settings.dialog = Some(next.clone());
                            cx.notify();
                        }))
                        .into_any_element()
                })
                .collect();
            div()
                .child(heading(i18n::t(i18n::MAC_SETTINGS_INHERIT_FROM_IT)))
                .child(div().flex().flex_wrap().gap(px(16.)).children(boxes))
        });
        div()
            .when(!tops.is_empty(), |d| {
                d.child(heading(i18n::t(i18n::MAC_SETTINGS_PARENT_TEAM)))
                    .child(div().flex().flex_wrap().gap(px(6.)).children(parents))
            })
            .children(taken)
    }
}

/// A choice among a few, as a chip.
fn select_chip(
    key: String,
    label: String,
    on: bool,
    cx: &mut Context<Tracklet>,
) -> gpui::Stateful<Div> {
    let t = theme(cx);
    div()
        .id(SharedString::from(key.clone()))
        .pressable_selected(label.clone(), on)
        .relative()
        .when(ui::probes_enabled(), |d| d.child(ui::probe(key)))
        .h(px(28.))
        .px(px(10.))
        .flex()
        .items_center()
        .rounded(t.radii.md)
        .border_1()
        .border_color(if on {
            t.colors.border_focus
        } else {
            t.colors.border_subtle
        })
        .cursor_pointer()
        .text_size(t.text.body)
        .when(on, |d| d.bg(t.colors.control_active))
        .when(!on, |d| d.hover_bg(t.colors.row_hover, t.radii.md))
        .child(label)
}

/// Valid key.
pub(crate) fn valid_key(k: &str) -> bool {
    (2..=5).contains(&k.chars().count())
        && k.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
        && k.chars().all(|c| c.is_ascii_alphanumeric())
}
