//! Create-issue modal: open, submit, picker results for the draft.
//! Owns: `impl Tracklet` methods for this concern. Entry points: open_create,
//! open_create_in_state, submit_create.
use crate::app::{CreateState, Opt, Overlay, PickerKind, Tracklet, focus_input};
use crate::data::View;
use crate::i18n;
use gpui::{AppContext as _, Context, Window};
use ui::{TextInput, TextInputEvent};
use uuid::Uuid;
use web_time::Instant;

impl Tracklet {
    pub fn open_create(
        &mut self,
        parent: Option<Uuid>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(team) = self.current_team() else {
            self.toasts.push((
                i18n::t(i18n::MAC_APP_CREATE_ATEAM_FIRST).into(),
                Instant::now(),
            ));
            return;
        };
        // Tab walks the modal's fields (the modal's focus trap).
        let title = cx
            .new(|cx| TextInput::new(cx, i18n::t(i18n::MAC_ISSUES_ISSUE_TITLE), false).tab_stop());
        let desc = cx.new(|cx| {
            TextInput::new(cx, i18n::t(i18n::MAC_ISSUES_ADD_DESCRIPTION), true).tab_stop()
        });
        let sub_issues = cx.new(|cx| {
            TextInput::new(cx, i18n::t(i18n::MAC_APP_SUB_ISSUES_ONE_PER_LINE), true).tab_stop()
        });
        let mut subs = vec![];
        subs.push(cx.subscribe_in(
            &title,
            window,
            |this: &mut Self, input, ev: &TextInputEvent, window, cx| match ev {
                TextInputEvent::Submit => {
                    this.submit_create(input.read(cx).text().to_string(), window, cx)
                }
                TextInputEvent::Cancel => this.request_close_create(window, cx),
                _ => {}
            },
        ));
        for input in [&desc, &sub_issues] {
            subs.push(cx.subscribe_in(
                input,
                window,
                |this: &mut Self, _i, ev: &TextInputEvent, window, cx| {
                    match ev {
                        TextInputEvent::Cancel => this.request_close_create(window, cx),
                        TextInputEvent::Submit => {
                            if let Some(t) = this
                                .create
                                .as_ref()
                                .map(|c| c.title.read(cx).text().to_string())
                            {
                                this.submit_create(t, window, cx)
                            }
                        }
                        _ => {}
                    }
                },
            ));
        }
        self.create = Some(CreateState {
            repeat: None,
            draft: None,
            confirm_close: false,
            ask_focus: cx.focus_handle(),
            title: title.clone(),
            desc,
            sub_issues,
            team,
            state: None,
            priority: 0,
            assignee: if matches!(self.view, View::MyIssues) {
                Some(self.me)
            } else {
                None
            },
            parent,
            project: None,
            labels: vec![],
            due: None,
            estimate: None,
            create_more: false,
            files: vec![],
            template: None,
            applied: None,
            _subs: subs,
        });
        self.overlay = Overlay::Create;
        focus_input(&title, window, cx);
        cx.notify();
    }
    /// Open the create modal with the status preset (board column and list group `+` buttons).
    pub fn open_create_in_state(
        &mut self,
        state: Option<Uuid>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_create(None, window, cx);
        if let Some(c) = &mut self.create {
            c.state = state;
        }
    }
    pub fn submit_create(&mut self, title: String, window: &mut Window, cx: &mut Context<Self>) {
        if self.create.as_ref().is_some_and(|c| c.template.is_some()) {
            return self.save_template(window, cx);
        }
        if title.trim().is_empty() {
            self.toasts.push((
                i18n::t(i18n::MAC_APP_GIVE_THE_ISSUE_ATITLE).into(),
                Instant::now(),
            ));
            cx.notify();
            return;
        }
        let Some(mut c) = self.create.take() else {
            return;
        };
        let desc = c.desc.read(cx).text().to_string();
        let id = self.create_issue(&c, title.trim().to_string(), desc, cx);
        if let Some(id) = id {
            self.forget_open_draft(c.draft, cx);
            self.send_new_files(id, std::mem::take(&mut c.files), cx);
        }
        if let Some(id) = id {
            // One-time highlight for the new row (list) / card (board).
            ui::motion::flash([id.as_u128()]);
        }
        if c.create_more {
            c.draft = None;
            // Keep the modal open with the other properties retained.
            c.title.update(cx, |i, cx| i.set_text("", cx));
            c.desc.update(cx, |i, cx| i.set_text("", cx));
            c.sub_issues.update(cx, |i, cx| i.set_text("", cx));
            focus_input(&c.title, window, cx);
            let again = c.applied.as_ref().map(|a| a.id);
            self.create = Some(c);
            if let Some(template) = again {
                // The next issue starts from the same template.
                if let Some(c) = &mut self.create {
                    c.applied = None;
                }
                self.apply_template(Some(template), cx);
            }
            self.toasts
                .push((i18n::t(i18n::MAC_APP_ISSUE_CREATED).into(), Instant::now()));
            cx.notify();
            return;
        }
        crate::screens::shared::presence::stash(
            "overlay",
            crate::screens::shared::presence::OverlayGhost {
                overlay: Overlay::Create,
                create: Some(c),
                picker: None,
            },
        );
        self.overlay = Overlay::None;
        window.focus(&self.focus, cx);
        if let Some(id) = id
            && let Some(ix) = self.query.ids().iter().position(|x| *x == id)
        {
            self.cursor = ix;
            if let Some(p) = self.issue_pos.get(ix) {
                self.list_state.scroll_to_reveal_item(*p);
            }
        }
        cx.notify();
    }
    /// `⌘⇧↵`: create this issue and keep the modal open (properties retained) for the next one.
    pub fn submit_create_and_next(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(c) = self.create.as_mut().filter(|c| c.template.is_none()) else {
            return self.save_template(window, cx);
        };
        let (keep, title) = (c.create_more, c.title.read(cx).text().to_string());
        c.create_more = true;
        self.submit_create(title, window, cx);
        if let Some(c) = &mut self.create {
            c.create_more = keep;
        }
    }
    pub(in crate::app) fn apply_create_picker(
        &mut self,
        kind: PickerKind,
        opt: Opt,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let PickerKind::Template = kind {
            self.apply_template(opt.value.as_id(), cx);
            return self.close_picker(window, cx);
        }
        let Some(c) = &mut self.create else { return };
        match kind {
            PickerKind::TemplateScope => {
                // What belonged to the previous scope does not follow.
                c.team = opt.value.as_id().unwrap_or_default();
                c.state = None;
                let team = c.team;
                c.labels.retain(|l| self.lookup.label_fits(*l, team));
            }
            PickerKind::Recurrence => c.repeat = crate::data::cadence_of(&opt.value),
            PickerKind::Status => c.state = opt.value.as_id(),
            PickerKind::Priority => c.priority = opt.value.as_int().unwrap_or(0),
            PickerKind::Assignee => c.assignee = opt.value.as_id(),
            PickerKind::Project => c.project = opt.value.as_id(),
            PickerKind::Estimate => c.estimate = opt.value.as_int(),
            PickerKind::Parent => c.parent = opt.value.as_id(),
            PickerKind::Label => {
                if let Some(l) = opt.toggle {
                    if let Some(i) = c.labels.iter().position(|x| *x == l) {
                        c.labels.remove(i);
                    } else {
                        c.labels.push(l);
                    }
                    if let Some(p) = &mut self.picker {
                        for o in p.all.iter_mut().chain(p.shown.iter_mut()) {
                            if o.toggle == Some(l) {
                                o.active = !o.active;
                            }
                        }
                    }
                    cx.notify();
                    return;
                }
            }
            _ => {}
        }
        self.close_picker(window, cx);
    }
}
