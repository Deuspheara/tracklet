//! Saved drafts of new issues: closing the composer offers to keep what was written, the
//! Drafts page reopens or discards them, and creating the issue removes its draft.
//! Owns: `Tracklet::{drafts, draft_of_composer, request_close_create, save_draft,
//! discard_composer, keep_writing, open_draft, delete_draft, forget_open_draft}`.
//! Entry points: the composer's close controls, "Save as draft", the Drafts page.
//! Not allowed: rendering.
use crate::app::Tracklet;
use crate::data::DraftData;
use crate::i18n;
use gpui::{Context, Window};
use model::Entity as _;
use model::*;
use protocol::Op;
use sync_client::runtime::now_ms;
use uuid::Uuid;
use web_time::Instant;

impl Tracklet {
    /// My drafts, the latest first.
    pub(crate) fn drafts(&self) -> Vec<(Uuid, DraftData, i64)> {
        let mut out: Vec<(Uuid, DraftData, i64)> = self.sync.read(|c| {
            c.pool
                .by_index(ModelKind::SavedDraft, "user_id", self.me)
                .filter_map(|r| {
                    let data = serde_json::from_str(r.str("data")).ok()?;
                    Some((r.id, data, r.int("updated_at")))
                })
                .collect()
        });
        out.sort_by_key(|d| (std::cmp::Reverse(d.2), d.0));
        out
    }

    /// What the composer holds now.
    fn draft_of_composer(&self, cx: &Context<Self>) -> Option<DraftData> {
        let c = self.create.as_ref().filter(|c| c.template.is_none())?;
        let text = |i: &gpui::Entity<ui::TextInput>| i.read(cx).text().to_string();
        Some(DraftData {
            title: text(&c.title),
            description: text(&c.desc),
            sub_issues: text(&c.sub_issues),
            team: c.team,
            state: c.state,
            priority: c.priority,
            assignee: c.assignee,
            parent: c.parent,
            project: c.project,
            labels: c.labels.clone(),
            due: c.due,
            estimate: c.estimate,
            repeat: c.repeat,
        })
    }

    /// Esc, the cross or a press outside: with something written that is not saved as it is,
    /// ask first. Asked again, go back to writing.
    pub(crate) fn request_close_create(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(c) = self.create.as_ref().filter(|_| self.picker.is_none()) else {
            return self.close_overlay(window, cx);
        };
        if c.confirm_close {
            return self.keep_writing(window, cx);
        }
        let saved = c
            .draft
            .and_then(|id| self.drafts().into_iter().find(|d| d.0 == id).map(|d| d.1));
        let applied = c.applied.clone();
        let worth_asking = self.draft_of_composer(cx).is_some_and(|d| {
            // A template's own text is not something the user wrote.
            let from_template = applied.as_ref().is_some_and(|a| {
                a.title == d.title && a.description == d.description && a.sub_issues == d.sub_issues
            });
            d.has_text() && !from_template && saved.as_ref() != Some(&d)
        });
        // Chosen files are lost on close, so ask.
        if !worth_asking && c.files.is_empty() {
            return self.close_overlay(window, cx);
        }
        if let Some(c) = &mut self.create {
            c.confirm_close = true;
            window.focus(&c.ask_focus, cx);
        }
        cx.notify();
    }

    pub(crate) fn keep_writing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(c) = &mut self.create else { return };
        c.confirm_close = false;
        let title = c.title.clone();
        crate::app::focus_input(&title, window, cx);
        cx.notify();
    }

    /// Close without saving; a draft opened for editing stays as it was.
    pub(crate) fn discard_composer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_overlay(window, cx);
    }

    /// Keep the composer's content as a draft and close it.
    pub(crate) fn save_draft(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(data) = self.draft_of_composer(cx).filter(DraftData::has_text) else {
            return;
        };
        let held = self.create.as_ref().and_then(|c| c.draft);
        let Ok(text) = serde_json::to_string(&data) else {
            return;
        };
        let model = ModelKind::SavedDraft;
        let exists = held.filter(|id| self.sync.read(|c| c.pool.get(model, *id).is_some()));
        let op = match exists {
            Some(id) => Op::Update {
                model,
                id,
                fields: Fields::from([
                    ("data".to_string(), Value::Str(text)),
                    ("updated_at".to_string(), Value::Int(now_ms())),
                ]),
            },
            None => {
                let id = self.sync.with_core(|c| c.new_id());
                let row = SavedDraft {
                    id,
                    user_id: self.me,
                    data: text,
                    updated_at: now_ms(),
                };
                Op::Insert {
                    model,
                    id,
                    fields: row.to_fields(),
                }
            }
        };
        self.mutate(vec![op], cx);
        self.toasts
            .push((i18n::t(i18n::MAC_APP_DRAFT_SAVED).into(), Instant::now()));
        self.close_overlay(window, cx);
    }

    /// Open the composer on a saved draft.
    pub(crate) fn open_draft(&mut self, id: Uuid, window: &mut Window, cx: &mut Context<Self>) {
        let Some((_, data, _)) = self.drafts().into_iter().find(|d| d.0 == id) else {
            return;
        };
        self.open_create(None, window, cx);
        let l = self.lookup.clone();
        let issue_there = |i: &Uuid| {
            self.sync
                .read(|c| c.pool.get(ModelKind::Issue, *i).is_some())
        };
        let parent = data.parent.filter(issue_there);
        let Some(c) = &mut self.create else { return };
        c.draft = Some(id);
        c.title.update(cx, |i, cx| i.set_text(&data.title, cx));
        c.desc.update(cx, |i, cx| i.set_text(&data.description, cx));
        c.sub_issues
            .update(cx, |i, cx| i.set_text(&data.sub_issues, cx));
        if l.team(data.team).is_some() {
            c.team = data.team;
        }
        let team = c.team;
        c.state = data
            .state
            .filter(|s| l.states.get(s).is_some_and(|s| s.team == team));
        c.priority = data.priority.clamp(0, 4);
        c.assignee = data.assignee.filter(|u| l.users.contains_key(u));
        c.parent = parent;
        c.project = data
            .project
            .filter(|p| l.projects.iter().any(|x| x.id == *p));
        c.labels = data
            .labels
            .into_iter()
            .filter(|x| l.labels.contains_key(x) && l.label_fits(*x, team))
            .collect();
        c.due = data.due;
        c.estimate = data.estimate;
        c.repeat = data.repeat;
        cx.notify();
    }

    pub(crate) fn delete_draft(&mut self, id: Uuid, cx: &mut Context<Self>) {
        self.mutate_with_undo_toast(
            vec![Op::Delete {
                model: ModelKind::SavedDraft,
                id,
            }],
            i18n::t(i18n::MAC_APP_DRAFT_DELETED).into(),
            cx,
        );
        cx.notify();
    }

    /// The issue was created: its draft is done with.
    pub(in crate::app) fn forget_open_draft(&mut self, id: Option<Uuid>, cx: &mut Context<Self>) {
        let model = ModelKind::SavedDraft;
        if let Some(id) = id.filter(|id| self.sync.read(|c| c.pool.get(model, *id).is_some())) {
            self.mutate(vec![Op::Delete { model, id }], cx);
        }
    }
}
