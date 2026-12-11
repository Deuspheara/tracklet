//! Comments: submit the composer, reply threads, edit and delete own comments, fold threads.
//! Owns: `impl Tracklet` methods for this concern. Entry points: submit_comment, start_reply,
//! start_comment_edit, save_comment_edit, delete_comment, toggle_thread.
use crate::app::Tracklet;
use crate::data::{merge_text, splice_between};
use crate::i18n;
use gpui::{AppContext as _, Context, Window};
use model::Entity as _;
use model::richtext::{self, RichDoc};
use model::*;
use protocol::Op;
use sync_client::runtime::now_ms;
use ui::{TextInput, TextInputEvent};
use uuid::Uuid;
use web_time::Instant;

impl Tracklet {
    /// Send the composer's rich body (marks and blocks included); a reply when `reply_to` is set.
    pub fn submit_comment(&mut self, cx: &mut Context<Self>) {
        let Some(d) = &mut self.detail else { return };
        if d.comment.read(cx).text().trim().is_empty() {
            return;
        }
        let (id, body, parent) = (d.id, d.comment_doc.snapshot(), d.reply_to.take());
        d.comment_doc = RichDoc::from_snapshot(&[]);
        d.comment.update(cx, |i, cx| i.set_text("", cx));
        d.scroll.scroll_to_bottom();
        self.add_comment_body(id, body, parent, cx);
    }
    pub fn add_comment_body(
        &mut self,
        issue: Uuid,
        body: Vec<u8>,
        parent: Option<Uuid>,
        cx: &mut Context<Self>,
    ) -> Option<Uuid> {
        let team = self.sync.read(|c| {
            c.pool
                .get(ModelKind::Issue, issue)
                .and_then(|r| r.id_field("team_id"))
        })?;
        let id = self.sync.with_core(|c| c.new_id());
        let c = Comment {
            id,
            team_id: team,
            issue_id: issue,
            author_id: self.me,
            body: LoroBytes(body),
            parent_id: parent,
            created_at: now_ms(),
        };
        self.mutate(
            vec![Op::Insert {
                model: ModelKind::Comment,
                id,
                fields: c.to_fields(),
            }],
            cx,
        );
        Some(id)
    }

    /// Reply to `comment`: the composer shows who and the next send becomes a child comment.
    pub fn start_reply(&mut self, comment: Uuid, window: &mut Window, cx: &mut Context<Self>) {
        // Replies attach to the thread root.
        let root = self.sync.read(|c| {
            c.pool
                .get(ModelKind::Comment, comment)
                .map(|r| r.id_field("parent_id").unwrap_or(comment))
        });
        let Some(d) = &mut self.detail else { return };
        d.reply_to = root;
        d.scroll.scroll_to_bottom();
        crate::app::focus_input(&d.comment, window, cx);
        cx.notify();
    }

    /// Drop the pending reply target.
    pub fn cancel_reply(&mut self, cx: &mut Context<Self>) {
        if let Some(d) = &mut self.detail {
            d.reply_to = None;
        }
        cx.notify();
    }

    /// Fold or unfold the replies of thread `root`.
    pub fn toggle_thread(&mut self, root: Uuid, cx: &mut Context<Self>) {
        if let Some(d) = &mut self.detail
            && !d.collapsed.remove(&root)
        {
            d.collapsed.insert(root);
        }
        cx.notify();
    }

    /// Edit my own comment in place (plain text editor; Enter saves, Esc cancels).
    pub fn start_comment_edit(&mut self, id: Uuid, window: &mut Window, cx: &mut Context<Self>) {
        let (author, text) = self.sync.read(|c| {
            c.pool
                .get(ModelKind::Comment, id)
                .map_or((None, String::new()), |r| {
                    let body = match r.get("body") {
                        Some(Value::Bytes(b)) => richtext::to_plain(b),
                        _ => String::new(),
                    };
                    (r.id_field("author_id"), body)
                })
        });
        if author != Some(self.me) {
            return;
        }
        let input = cx.new(|cx| {
            let mut t = TextInput::new(cx, i18n::t(i18n::MAC_APP_EDIT_COMMENT), true);
            t.set_text(&text, cx);
            t
        });
        let sub = cx.subscribe_in(
            &input,
            window,
            |this: &mut Self, _i, ev: &TextInputEvent, window, cx| match ev {
                TextInputEvent::Submit => this.save_comment_edit(window, cx),
                TextInputEvent::Cancel => this.cancel_comment_edit(window, cx),
                _ => {}
            },
        );
        let Some(d) = &mut self.detail else { return };
        d._subs.push(sub);
        crate::app::focus_input(&input, window, cx);
        d.editing = Some((id, input));
        d.editing_base = text;
        cx.notify();
    }

    /// Leave the editor without saving.
    pub fn cancel_comment_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(d) = &mut self.detail {
            d.editing = None;
        }
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// Write the edited text back as one undoable CRDT update of the body. Only what changed in
    /// the editor is replayed: text that arrived while it was open stays.
    pub fn save_comment_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((id, input)) = self.detail.as_ref().and_then(|d| d.editing.clone()) else {
            return;
        };
        let base = self
            .detail
            .as_ref()
            .map(|d| d.editing_base.clone())
            .unwrap_or_default();
        let text = input.read(cx).text().to_string();
        if !text.trim().is_empty() && text != base {
            let saved = self.sync.with_core(|c| {
                c.edit_text(
                    ModelKind::Comment,
                    id,
                    "body",
                    |current| splice_between(current, &merge_text(&base, &text, current)),
                    now_ms(),
                )
            });
            if let Err(e) = saved {
                self.toasts.push((e.to_string(), Instant::now()));
            }
            self.after_local(cx);
        }
        self.cancel_comment_edit(window, cx);
    }

    /// Delete my own comment (replies move to the top level); one undo step restores it.
    pub fn delete_comment(&mut self, id: Uuid, cx: &mut Context<Self>) {
        let (mine, replies) = self.sync.read(|c| {
            let r = c.pool.get(ModelKind::Comment, id);
            let issue = r.and_then(|r| r.id_field("issue_id"));
            let replies: Vec<Uuid> = issue
                .map(|i| {
                    c.pool
                        .by_index(ModelKind::Comment, "issue_id", i)
                        .filter(|x| x.id_field("parent_id") == Some(id))
                        .map(|x| x.id)
                        .collect()
                })
                .unwrap_or_default();
            (
                r.is_some_and(|r| r.id_field("author_id") == Some(self.me)),
                replies,
            )
        });
        if !mine {
            return;
        }
        let mut ops: Vec<Op> = replies
            .into_iter()
            .map(|r| {
                let mut f = Fields::new();
                f.insert("parent_id".into(), Value::Null);
                Op::Update {
                    model: ModelKind::Comment,
                    id: r,
                    fields: f,
                }
            })
            .collect();
        // The server drops every reaction with the comment and brings the others back when the
        // comment is restored. Removing mine explicitly lets Undo show them again at once.
        ops.extend(self.my_reactions_on(id).into_iter().map(|id| Op::Delete {
            model: ModelKind::Reaction,
            id,
        }));
        ops.push(Op::Delete {
            model: ModelKind::Comment,
            id,
        });
        self.mutate_with_undo_toast(ops, i18n::t(i18n::MAC_APP_COMMENT_DELETED).into(), cx);
    }
}

impl Tracklet {
    /// Name of the author the composer is replying to, if any.
    pub(crate) fn reply_target_name(&self) -> Option<String> {
        let id = self.detail.as_ref()?.reply_to?;
        let author = self.sync.read(|c| {
            c.pool
                .get(ModelKind::Comment, id)
                .and_then(|r| r.id_field("author_id"))
        })?;
        Some(self.lookup.user_name(author))
    }
}
