//! Issue detail pane: open/close, title flush, sync from pool.
//! Owns: `impl Tracklet` methods for this concern. Entry points: open_detail, close_detail, flush_title.
use crate::app::{Detail, Tracklet};
use crate::i18n;
use gpui::{AppContext as _, Context, Window};
use model::richtext::RichDoc;
use model::*;
use sync_client::runtime::now_ms;
use ui::input::RichEvent;
use ui::{TextInput, TextInputEvent};
use uuid::Uuid;
use web_time::Instant;

impl Tracklet {
    pub fn open_detail(&mut self, id: Uuid, window: &mut Window, cx: &mut Context<Self>) {
        self.sync.want(ModelKind::Comment, "issue_id", id);
        self.sync.want(ModelKind::IssueHistory, "issue_id", id);
        self.sync.want(ModelKind::Reaction, "issue_id", id);
        self.sync.want(ModelKind::GitLink, "issue_id", id);
        self.sync.want(ModelKind::ExternalLink, "issue_id", id);
        self.sync.want(ModelKind::IssueWorkspace, "issue_id", id);
        self.sync
            .want(ModelKind::IssueDescriptionVersion, "issue_id", id);
        self.sync.send_presence(Some(id), false, None);
        let (title_text, desc_snapshot) = self.sync.read(|c| {
            let r = c.pool.get(ModelKind::Issue, id);
            (
                r.map(|r| r.str("title").to_string()).unwrap_or_default(),
                match r.and_then(|r| r.get("description")) {
                    Some(Value::Bytes(b)) => b.clone(),
                    _ => vec![],
                },
            )
        });
        let rich = RichDoc::from_snapshot(&desc_snapshot);
        let lay = rich.layout();
        let unformatted = model::markdown::unformatted(&lay).is_some();
        let cands = self.mention_candidates();
        let title = cx.new(|cx| {
            let mut t = TextInput::new(cx, i18n::t(i18n::MAC_ISSUES_ISSUE_TITLE), false).wrapping();
            t.set_text(&title_text, cx);
            t
        });
        let desc = cx.new(|cx| {
            let mut t = TextInput::new_rich(cx, i18n::t(i18n::MAC_APP_ADD_ADESCRIPTION));
            t.set_rich_text(&lay.text, lay.runs.clone(), lay.blocks.clone(), cx);
            t.set_mention_candidates(cands.clone());
            t
        });
        let comment = cx.new(|cx| {
            let mut t = TextInput::new_rich(cx, i18n::t(i18n::MAC_ISSUES_LEAVE_COMMENT));
            t.set_mention_candidates(cands.clone());
            t
        });
        let mut subs = vec![];
        subs.push(cx.subscribe_in(
            &title,
            window,
            move |this: &mut Self, _i, ev: &TextInputEvent, window, cx| match ev {
                TextInputEvent::Changed { .. } => this.title_changed(cx),
                TextInputEvent::Submit | TextInputEvent::Cancel => {
                    this.flush_title(cx);
                    window.focus(&this.focus, cx);
                }
                _ => {}
            },
        ));
        subs.push(cx.subscribe_in(
            &desc,
            window,
            move |this: &mut Self, _i, ev: &TextInputEvent, window, cx| match ev {
                TextInputEvent::Changed { replaced, with } => {
                    this.desc_changed(replaced.clone(), with.clone(), cx)
                }
                TextInputEvent::Cancel => {
                    this.flush_desc(cx);
                    window.focus(&this.focus, cx);
                }
                _ => {}
            },
        ));
        subs.push(cx.subscribe_in(
            &desc,
            window,
            move |this: &mut Self, _i, ev: &RichEvent, _window, cx| this.desc_rich(ev, cx),
        ));
        subs.push(cx.subscribe_in(
            &comment,
            window,
            move |this: &mut Self, _input, ev: &TextInputEvent, window, cx| match ev {
                TextInputEvent::Changed { replaced, with } => {
                    if let Some(d) = &mut this.detail {
                        d.comment_doc.edit_bytes(replaced.clone(), with);
                        // The box ends the page: a growing comment keeps the end in sight.
                        d.scroll.scroll_to_bottom();
                        let id = d.id;
                        this.refresh_comment_styles(cx);
                        this.sync.send_presence(Some(id), true, None);
                    }
                }
                TextInputEvent::Submit => this.submit_comment(cx),
                TextInputEvent::Cancel => {
                    this.cancel_reply(cx);
                    window.focus(&this.focus, cx)
                }
                _ => {}
            },
        ));
        subs.push(cx.subscribe_in(
            &comment,
            window,
            move |this: &mut Self, _i, ev: &RichEvent, _window, cx| this.comment_rich(ev, cx),
        ));
        let sub_input =
            cx.new(|cx| TextInput::new(cx, i18n::t(i18n::MAC_APP_SUB_ISSUE_TITLE), false));
        subs.push(cx.subscribe_in(
            &sub_input,
            window,
            move |this: &mut Self, input, ev: &TextInputEvent, window, cx| match ev {
                TextInputEvent::Submit => {
                    let text = input.read(cx).text().to_string();
                    this.submit_sub_issue(&text, window, cx)
                }
                TextInputEvent::Cancel => this.close_sub_composer(window, cx),
                _ => {}
            },
        ));
        self.detail = Some(Detail {
            sub_input,
            sub_composing: false,
            reply_to: None,
            collapsed: Default::default(),
            editing: None,
            editing_base: String::new(),
            reaction_picker: None,
            id,
            title,
            desc,
            comment,
            rich,
            comment_doc: RichDoc::from_snapshot(&[]),
            desc_seen: desc_snapshot,
            desc_pending: vec![],
            unformatted,
            demo_cursors: None,
            title_gen: 0,
            desc_gen: 0,
            scroll: gpui::ScrollHandle::new(),
            _subs: subs,
        });
        cx.notify();
    }
    pub fn close_detail(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.flush_title(cx);
        self.flush_desc(cx);
        self.detail = None;
        self.sync.send_presence(None, false, None);
        window.focus(&self.focus, cx);
        cx.notify();
    }
    // Title and description edits flush after 150 ms of idle time (or on blur / submit).
    pub(in crate::app) fn title_changed(&mut self, cx: &mut Context<Self>) {
        let Some(d) = &mut self.detail else { return };
        d.title_gen += 1;
        let gen_ = d.title_gen;
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(ui::motion::TEXT_FLUSH_DEBOUNCE)
                .await;
            let _ = this.update(cx, |t, cx| {
                if t.detail.as_ref().is_some_and(|d| d.title_gen == gen_) {
                    t.flush_title(cx);
                }
            });
        })
        .detach();
    }
    pub fn flush_title(&mut self, cx: &mut Context<Self>) {
        let Some(d) = &self.detail else { return };
        let text = d.title.read(cx).text().to_string();
        let id = d.id;
        let cur = self.sync.read(|c| {
            c.pool
                .get(ModelKind::Issue, id)
                .map(|r| r.str("title").to_string())
        });
        if text.trim().is_empty() || cur.as_deref() == Some(text.as_str()) {
            return;
        }
        let mut f = Fields::new();
        f.insert("title".into(), Value::Str(text));
        if self
            .sync
            .with_core(|c| c.mutate_coalesced(ModelKind::Issue, id, f, now_ms()))
            .is_err()
        {
            self.toasts.push((
                i18n::t(i18n::MAC_APP_TITLE_IS_INVALID).into(),
                Instant::now(),
            ));
        }
        self.after_local(cx);
    }
    /// Remote changes to the open issue (title, description) flow into idle editors.
    pub(in crate::app) fn sync_detail_from_pool(&mut self, cx: &mut Context<Self>) {
        let Some(d) = &mut self.detail else { return };
        let id = d.id;
        let (title, desc_bytes) = self
            .sync
            .read(|c| {
                c.pool.get(ModelKind::Issue, id).map(|r| {
                    (
                        r.str("title").to_string(),
                        match r.get("description") {
                            Some(Value::Bytes(b)) => b.clone(),
                            _ => vec![],
                        },
                    )
                })
            })
            .unwrap_or_default();
        if !d.title.read(cx).text().eq(&title) && d.title_gen == 0 {
            d.title.update(cx, |t, cx| t.set_text(&title, cx));
        }
        if d.desc_pending.is_empty() && d.desc_seen != desc_bytes {
            // merge the server value into the local replica (idempotent, keeps undo history)
            d.rich.import(&desc_bytes);
            d.desc_seen = desc_bytes;
            let lay = d.rich.layout();
            d.unformatted = model::markdown::unformatted(&lay).is_some();
            d.desc.update(cx, |t, cx| {
                if t.text() == lay.text {
                    t.set_styles(&lay.text.clone(), lay.runs, lay.blocks, cx)
                } else {
                    t.set_rich_text(&lay.text, lay.runs, lay.blocks, cx)
                }
            });
        }
    }
}
