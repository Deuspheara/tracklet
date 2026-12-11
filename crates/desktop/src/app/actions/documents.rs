//! Documents: creating (blank or from a template), opening and keeping the open one in step,
//! editing its title and text, archiving, templates and following.
//! Owns: `Tracklet::{documents, create_document, open_document_page, doc_edited, doc_rich,
//! flush_document, sync_document, set_document_template, archive_document, toggle_following,
//! restore_version}`. Entry points: the documents screens, resource sections, command menu.
//! Not allowed: rendering.
use crate::app::{DocHome, DocPage, DocPanel, Tracklet};
use crate::data::{DocRow, View, document_versions, documents_in};
use crate::i18n;
use gpui::{AppContext as _, Context, Window};
use model::Entity as _;
use model::richtext::{self, RichDoc};
use model::*;
use protocol::Op;
use sync_client::runtime::now_ms;
use ui::input::RichEvent;
use ui::{TextInput, TextInputEvent};
use uuid::Uuid;

fn bytes(r: &Row, field: &str) -> Vec<u8> {
    match r.get(field) {
        Some(Value::Bytes(b)) => b.clone(),
        _ => vec![],
    }
}

impl Tracklet {
    pub(crate) fn documents(&self, keep: impl Fn(&DocRow) -> bool) -> Vec<DocRow> {
        self.sync.read(|c| documents_in(&c.pool, keep))
    }

    /// Create a document in `home`, copying template `from` if any, follow it and open it.
    pub(crate) fn create_document(
        &mut self,
        home: DocHome,
        from: Option<Uuid>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // A project's document belongs to the project's first team, an issue's to its team.
        let team = home
            .issue
            .and_then(|i| self.issue_team(i))
            .or(home.team)
            .or_else(|| {
                home.project
                    .and_then(|p| self.project_teams(p).first().copied())
            });
        let template = from.and_then(|t| {
            self.sync.read(|c| {
                let r = c.pool.get(ModelKind::Document, t)?;
                Some((r.str("title").to_string(), bytes(r, "content")))
            })
        });
        let (title, content) = match template {
            // A copy shares no history with its template.
            Some((title, content)) => {
                let layout = richtext::layout_of(&content);
                (title, richtext::from_layout(&layout))
            }
            None => (String::new(), richtext::from_plain("")),
        };
        let id = self.sync.with_core(|c| c.new_id());
        let doc = Document {
            id,
            team_id: team,
            project_id: home.project,
            issue_id: home.issue,
            title,
            content: LoroBytes(content),
            creator_id: self.me,
            created_at: now_ms(),
            archived_at: None,
            is_template: false,
        };
        let follow = DocumentSubscription {
            id: document_subscription_id(self.me, id),
            user_id: self.me,
            document_id: id,
        };
        self.mutate(
            vec![
                Op::Insert {
                    model: ModelKind::Document,
                    id,
                    fields: doc.to_fields(),
                },
                Op::Insert {
                    model: ModelKind::DocumentSubscription,
                    id: follow.id,
                    fields: follow.to_fields(),
                },
            ],
            cx,
        );
        self.set_view(View::Document(id), window, cx);
        if let Some(p) = &self.doc {
            let title = p.title.clone();
            crate::app::focus_input(&title, window, cx);
        }
    }

    /// Called on every view change: leave the open document (sending what is pending) and set
    /// up the one now shown.
    pub(in crate::app) fn open_document_page(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let wanted = match self.view {
            View::Document(id) => Some(id),
            _ => None,
        };
        if self.doc.as_ref().map(|d| d.id) == wanted {
            return;
        }
        self.flush_document(cx);
        self.doc = None;
        let Some(id) = wanted else { return };
        self.sync
            .want(ModelKind::DocumentVersion, "document_id", id);
        self.sync
            .want(ModelKind::DocumentComment, "document_id", id);
        let (title_text, content) = self.sync.read(|c| {
            c.pool
                .get(ModelKind::Document, id)
                .map_or_else(Default::default, |r| {
                    (r.str("title").to_string(), bytes(r, "content"))
                })
        });
        let rich = RichDoc::from_snapshot(&content);
        let layout = rich.layout();
        let candidates = self.mention_candidates();
        let title = cx.new(|cx| {
            let mut t = TextInput::new(cx, i18n::t(i18n::MAC_APP_UNTITLED), false).wrapping();
            t.set_text(&title_text, cx);
            t
        });
        let body = cx.new(|cx| {
            let mut t =
                TextInput::new_rich(cx, i18n::t(i18n::MAC_APP_WRITE_OR_TYPE_FOR_BLOCKS_AND));
            t.set_rich_text(&layout.text, layout.runs, layout.blocks, cx);
            t.set_mention_candidates(candidates);
            t
        });
        let comment = cx.new(|cx| {
            TextInput::new(cx, i18n::t(i18n::MAC_DOCUMENTS_COMMENT_PLACEHOLDER), false).wrapping()
        });
        let subs = vec![
            cx.subscribe_in(
                &title,
                window,
                |this: &mut Self, _, ev: &TextInputEvent, window, cx| match ev {
                    TextInputEvent::Changed { .. } => this.doc_title_changed(cx),
                    TextInputEvent::Submit | TextInputEvent::Cancel => {
                        window.focus(&this.focus, cx)
                    }
                    _ => {}
                },
            ),
            cx.subscribe_in(
                &body,
                window,
                |this: &mut Self, _, ev: &TextInputEvent, window, cx| match ev {
                    TextInputEvent::Changed { replaced, with } => {
                        this.doc_edited(replaced.clone(), with, cx)
                    }
                    TextInputEvent::Cancel => {
                        this.flush_document(cx);
                        window.focus(&this.focus, cx);
                    }
                    _ => {}
                },
            ),
            cx.subscribe_in(
                &body,
                window,
                |this: &mut Self, _, ev: &RichEvent, _, cx| this.doc_rich(ev, cx),
            ),
            cx.subscribe_in(
                &comment,
                window,
                |this: &mut Self, _, ev: &TextInputEvent, window, cx| match ev {
                    TextInputEvent::Submit => this.submit_document_comment(cx),
                    TextInputEvent::Cancel => {
                        this.cancel_document_comment(cx);
                        window.focus(&this.focus, cx);
                    }
                    _ => {}
                },
            ),
        ];
        self.doc = Some(DocPage {
            menu: false,
            id,
            title,
            body,
            rich,
            seen: content,
            pending: vec![],
            flush_gen: 0,
            title_gen: 0,
            comment,
            quote: None,
            reply_to: None,
            panel: DocPanel::Comments,
            show_resolved: false,
            preview: None,
            scroll: Default::default(),
            panel_scroll: Default::default(),
            _subs: subs,
        });
    }

    fn doc_title_changed(&mut self, cx: &mut Context<Self>) {
        let Some(d) = &mut self.doc else { return };
        d.title_gen += 1;
        let (id, generation) = (d.id, d.title_gen);
        let title = d.title.read(cx).text().to_string();
        let fields = Fields::from([("title".to_string(), Value::Str(title))]);
        let sent = self
            .sync
            .with_core(|c| c.mutate_coalesced(ModelKind::Document, id, fields, now_ms()));
        if let Some(d) = &mut self.doc
            && d.title_gen == generation
        {
            d.title_gen = 0;
        }
        if sent.is_ok() {
            self.after_local(cx);
        }
    }

    pub(crate) fn doc_edited(
        &mut self,
        replaced: std::ops::Range<usize>,
        with: &str,
        cx: &mut Context<Self>,
    ) {
        let Some(d) = &mut self.doc else { return };
        d.pending.push(d.rich.edit_bytes(replaced, with));
        self.restyle_document(cx);
        self.schedule_document_flush(cx);
    }

    fn doc_rich(&mut self, ev: &RichEvent, cx: &mut Context<Self>) {
        let Some(d) = &mut self.doc else { return };
        let update = match ev {
            RichEvent::Format { range, mark, on } => d.rich.format_bytes(range.clone(), mark, *on),
            RichEvent::SetBlock { at, block } => d.rich.set_block_bytes(*at, *block),
            RichEvent::MentionAdded { range, mention } => {
                d.rich.mention_bytes(range.clone(), *mention)
            }
            RichEvent::Undo | RichEvent::Redo => {
                let undone = if matches!(ev, RichEvent::Undo) {
                    d.rich.undo()
                } else {
                    d.rich.redo()
                };
                if let Some(u) = undone {
                    d.pending.push(u);
                    let l = d.rich.layout();
                    d.body
                        .update(cx, |t, cx| t.set_rich_text(&l.text, l.runs, l.blocks, cx));
                    self.schedule_document_flush(cx);
                }
                return;
            }
            RichEvent::PasteImage { .. } | RichEvent::DropFiles(_) | RichEvent::PickImage => {
                let why = i18n::t(i18n::MAC_APP_PICTURES_GO_IN_ISSUE_DESCRIPTIONS_AND);
                self.toasts.push((why.into(), web_time::Instant::now()));
                cx.notify();
                return;
            }
            // The comment button follows the selection.
            RichEvent::Selection => return cx.notify(),
            _ => return,
        };
        if !update.is_empty() {
            d.pending.push(update);
            self.restyle_document(cx);
            self.schedule_document_flush(cx);
        }
    }

    fn restyle_document(&mut self, cx: &mut Context<Self>) {
        let Some(d) = &self.doc else { return };
        let l = d.rich.layout();
        d.body
            .update(cx, |t, cx| t.set_styles(&l.text, l.runs, l.blocks, cx));
    }

    fn schedule_document_flush(&mut self, cx: &mut Context<Self>) {
        let Some(d) = &mut self.doc else { return };
        d.flush_gen += 1;
        let generation = d.flush_gen;
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(ui::motion::TEXT_FLUSH_DEBOUNCE)
                .await;
            let _ = this.update(cx, |t, cx| {
                if t.doc.as_ref().is_some_and(|d| d.flush_gen == generation) {
                    t.flush_document(cx);
                }
            });
        })
        .detach();
    }

    pub(crate) fn flush_document(&mut self, cx: &mut Context<Self>) {
        let Some(d) = &mut self.doc else { return };
        if d.pending.is_empty() {
            return;
        }
        let id = d.id;
        let ops: Vec<Op> = d
            .pending
            .drain(..)
            .map(|update| Op::LoroUpdate {
                model: ModelKind::Document,
                id,
                field: "content".into(),
                update,
            })
            .collect();
        self.mutate(ops, cx);
    }

    /// Others' changes flow into the open document.
    pub(in crate::app) fn sync_document(&mut self, cx: &mut Context<Self>) {
        let Some(d) = &mut self.doc else { return };
        let id = d.id;
        let found = self.sync.read(|c| {
            c.pool
                .get(ModelKind::Document, id)
                .map(|r| (r.str("title").to_string(), bytes(r, "content")))
        });
        let Some((title, content)) = found else {
            return;
        };
        if d.title_gen == 0 && d.title.read(cx).text() != title {
            d.title.update(cx, |t, cx| t.set_text(&title, cx));
        }
        if d.pending.is_empty() && d.seen != content {
            d.rich.import(&content);
            d.seen = content;
            let l = d.rich.layout();
            d.body.update(cx, |t, cx| {
                if t.text() == l.text {
                    t.set_styles(&l.text.clone(), l.runs, l.blocks, cx)
                } else {
                    t.set_rich_text(&l.text, l.runs, l.blocks, cx)
                }
            });
        }
    }

    pub(crate) fn set_document_template(&mut self, id: Uuid, on: bool, cx: &mut Context<Self>) {
        self.mutate(
            vec![Op::Update {
                model: ModelKind::Document,
                id,
                fields: Fields::from([("is_template".to_string(), Value::Bool(on))]),
            }],
            cx,
        );
        cx.notify();
    }

    pub(crate) fn archive_document(
        &mut self,
        id: Uuid,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.flush_document(cx);
        self.set_view(View::Documents(None), window, cx);
        self.mutate_with_undo_toast(
            vec![Op::Archive {
                model: ModelKind::Document,
                id,
            }],
            i18n::t(i18n::MAC_APP_DOCUMENT_ARCHIVED).into(),
            cx,
        );
        cx.notify();
    }

    pub(crate) fn is_following(&self, document: Uuid) -> bool {
        let id = document_subscription_id(self.me, document);
        self.sync
            .read(|c| c.pool.get(ModelKind::DocumentSubscription, id).is_some())
    }

    pub(crate) fn toggle_following(&mut self, document: Uuid, cx: &mut Context<Self>) {
        let id = document_subscription_id(self.me, document);
        let model = ModelKind::DocumentSubscription;
        let op = if self.is_following(document) {
            Op::Delete { model, id }
        } else {
            let row = DocumentSubscription {
                id,
                user_id: self.me,
                document_id: document,
            };
            Op::Insert {
                model,
                id,
                fields: row.to_fields(),
            }
        };
        self.mutate(vec![op], cx);
        cx.notify();
    }

    /// Put a kept version's title and text back, as a new change.
    pub(crate) fn restore_version(&mut self, version: Uuid, cx: &mut Context<Self>) {
        self.flush_document(cx);
        let Some(id) = self.doc.as_ref().map(|d| d.id) else {
            return;
        };
        let found = self.sync.read(|c| {
            document_versions(&c.pool, id)
                .into_iter()
                .find(|v| v.id == version)
        });
        let (Some(v), Some(d)) = (found, &mut self.doc) else {
            return;
        };
        let update = d.rich.rewrite(&richtext::layout_of(&v.content));
        d.preview = None;
        let l = d.rich.layout();
        d.body
            .update(cx, |t, cx| t.set_rich_text(&l.text, l.runs, l.blocks, cx));
        d.title.update(cx, |t, cx| t.set_text(&v.title, cx));
        d.pending.push(update);
        self.flush_document(cx);
        self.mutate(
            vec![Op::Update {
                model: ModelKind::Document,
                id,
                fields: Fields::from([("title".to_string(), Value::Str(v.title))]),
            }],
            cx,
        );
        self.toasts.push((
            i18n::t(i18n::MAC_APP_VERSION_RESTORED).into(),
            web_time::Instant::now(),
        ));
        cx.notify();
    }
}
