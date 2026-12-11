//! Comments on a passage of the open document: quoting the selection, replying, resolving.
//! Owns: `Tracklet::{quote_selection, submit_document_comment, cancel_document_comment,
//! reply_to_thread, resolve_thread, show_passage}`.
//! Not allowed: rendering.
use crate::app::{DocPanel, Tracklet};
use crate::data::find_quote;
use crate::i18n;
use gpui::{Context, Window};
use model::Entity as _;
use model::*;
use protocol::Op;
use sync_client::runtime::now_ms;
use uuid::Uuid;
use web_time::Instant;

/// Longest passage kept with a comment, in characters.
const QUOTE: usize = 500;

impl Tracklet {
    /// Start a comment about the text selected in the document.
    pub(crate) fn quote_selection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(d) = &mut self.doc else { return };
        let picked = {
            let body = d.body.read(cx);
            let range = body.selection();
            (!range.is_empty()).then(|| {
                let text = body.text();
                let offset = text[..range.start].chars().count() as i64;
                let quote: String = text[range].chars().take(QUOTE).collect();
                (quote, offset)
            })
        };
        let Some(picked) = picked else {
            let how = i18n::t(i18n::MAC_APP_SELECT_THE_TEXT_TO_COMMENT_ON);
            self.toasts.push((how.into(), Instant::now()));
            return cx.notify();
        };
        d.quote = Some(picked);
        d.reply_to = None;
        d.panel = DocPanel::Comments;
        let input = d.comment.clone();
        crate::app::focus_input(&input, window, cx);
        cx.notify();
    }

    pub(crate) fn reply_to_thread(
        &mut self,
        root: Uuid,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(d) = &mut self.doc else { return };
        d.reply_to = Some(root);
        d.quote = None;
        let input = d.comment.clone();
        crate::app::focus_input(&input, window, cx);
        cx.notify();
    }

    pub(crate) fn cancel_document_comment(&mut self, cx: &mut Context<Self>) {
        let Some(d) = &mut self.doc else { return };
        (d.quote, d.reply_to) = (None, None);
        d.comment.update(cx, |t, cx| t.set_text("", cx));
        cx.notify();
    }

    pub(crate) fn submit_document_comment(&mut self, cx: &mut Context<Self>) {
        let Some(d) = &mut self.doc else { return };
        let body = d.comment.read(cx).text().trim().to_string();
        if body.is_empty() {
            return;
        }
        let document = d.id;
        let (quote, offset) = d.quote.take().unwrap_or_default();
        let parent = d.reply_to.take();
        d.comment.update(cx, |t, cx| t.set_text("", cx));
        let team = self.sync.read(|c| {
            c.pool
                .get(ModelKind::Document, document)
                .and_then(|r| r.id_field("team_id"))
        });
        let id = self.sync.with_core(|c| c.new_id());
        let row = DocumentComment {
            id,
            team_id: team,
            document_id: document,
            author_id: self.me,
            parent_id: parent,
            quote,
            offset,
            body,
            resolved_at: None,
            created_at: now_ms(),
        };
        self.mutate(
            vec![Op::Insert {
                model: ModelKind::DocumentComment,
                id,
                fields: row.to_fields(),
            }],
            cx,
        );
        cx.notify();
    }

    pub(crate) fn resolve_thread(&mut self, root: Uuid, resolved: bool, cx: &mut Context<Self>) {
        let at = if resolved {
            Value::Int(now_ms())
        } else {
            Value::Null
        };
        self.mutate(
            vec![Op::Update {
                model: ModelKind::DocumentComment,
                id: root,
                fields: Fields::from([("resolved_at".to_string(), at)]),
            }],
            cx,
        );
        cx.notify();
    }

    /// Select the passage a comment is about, if it is still there.
    pub(crate) fn show_passage(
        &mut self,
        quote: &str,
        offset: i64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(d) = &self.doc else { return };
        let body = d.body.clone();
        let found = find_quote(body.read(cx).text(), quote, offset);
        let Some(range) = found else {
            let gone = i18n::t(i18n::MAC_APP_THAT_PASSAGE_HAS_CHANGED_SINCE_THE);
            self.toasts.push((gone.into(), Instant::now()));
            return cx.notify();
        };
        crate::app::focus_input(&body, window, cx);
        body.update(cx, |t, cx| t.select(range, cx));
    }
}
