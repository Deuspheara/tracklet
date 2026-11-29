//! Rich-text editing for detail description and comment composer, mentions and remote cursors.
//! Owns: `impl Tracklet` methods for this concern. Entry points: desc_rich, comment_rich, flush_desc.
use crate::app::Tracklet;
use gpui::{App, Context};
use model::*;
use protocol::Op;
use ui::input::{MentionCandidate, RemoteCursor, RichEvent};

impl Tracklet {
    pub(in crate::app) fn desc_changed(
        &mut self,
        replaced: std::ops::Range<usize>,
        with: String,
        cx: &mut Context<Self>,
    ) {
        let Some(d) = &mut self.detail else { return };
        let upd = d.rich.edit_bytes(replaced, &with);
        d.desc_pending.push(upd);
        let id = d.id;
        self.refresh_desc_styles(cx);
        self.sync
            .send_presence(Some(id), true, self.desc_cursor_chars(cx));
        self.schedule_desc_flush(cx);
    }
    /// Rich edits from the description editor (marks, blocks, mentions, undo/redo).
    pub(in crate::app) fn desc_rich(&mut self, ev: &RichEvent, cx: &mut Context<Self>) {
        let Some(d) = &mut self.detail else { return };
        let upd = match ev {
            RichEvent::Format { range, mark, on } => {
                Some(d.rich.format_bytes(range.clone(), mark, *on))
            }
            RichEvent::SetBlock { at, block } => Some(d.rich.set_block_bytes(*at, *block)),
            RichEvent::MentionAdded { range, mention } => {
                Some(d.rich.mention_bytes(range.clone(), *mention))
            }
            RichEvent::Undo | RichEvent::Redo => {
                let u = if matches!(ev, RichEvent::Undo) {
                    d.rich.undo()
                } else {
                    d.rich.redo()
                };
                if let Some(u) = u {
                    d.desc_pending.push(u);
                    let lay = d.rich.layout();
                    d.desc.update(cx, |t, cx| {
                        t.set_rich_text(&lay.text, lay.runs, lay.blocks, cx)
                    });
                    self.schedule_desc_flush(cx);
                }
                return;
            }
            RichEvent::PasteImage { .. } | RichEvent::DropFiles(_) | RichEvent::PickImage => {
                return self.editor_files(false, ev, cx);
            }
            RichEvent::Selection => {
                let (id, c) = (d.id, self.desc_cursor_chars(cx));
                self.sync.send_presence(Some(id), false, c);
                return;
            }
            _ => None,
        };
        if let Some(u) = upd
            && !u.is_empty()
        {
            d.desc_pending.push(u);
            self.refresh_desc_styles(cx);
            self.schedule_desc_flush(cx);
        }
    }
    /// Turn a description stored as plain markdown into headings, lists and marks. One step:
    /// Cmd-Z in the editor brings the text back.
    pub fn format_description(&mut self, cx: &mut Context<Self>) {
        let Some(d) = &mut self.detail else { return };
        let Some(formatted) = model::markdown::unformatted(&d.rich.layout()) else {
            return;
        };
        d.desc_pending.push(d.rich.rewrite(&formatted));
        d.unformatted = false;
        let lay = d.rich.layout();
        d.desc.update(cx, |t, cx| {
            t.set_rich_text(&lay.text, lay.runs, lay.blocks, cx)
        });
        self.flush_desc(cx);
        cx.notify();
    }
    pub(in crate::app) fn comment_rich(&mut self, ev: &RichEvent, cx: &mut Context<Self>) {
        let Some(d) = &mut self.detail else { return };
        match ev {
            RichEvent::Format { range, mark, on } => {
                d.comment_doc.format_bytes(range.clone(), mark, *on);
            }
            RichEvent::SetBlock { at, block } => {
                d.comment_doc.set_block_bytes(*at, *block);
            }
            RichEvent::MentionAdded { range, mention } => {
                d.comment_doc.mention_bytes(range.clone(), *mention);
            }
            RichEvent::PasteImage { .. } | RichEvent::DropFiles(_) | RichEvent::PickImage => {
                return self.editor_files(true, ev, cx);
            }
            RichEvent::Undo | RichEvent::Redo => {
                let u = if matches!(ev, RichEvent::Undo) {
                    d.comment_doc.undo()
                } else {
                    d.comment_doc.redo()
                };
                if u.is_some() {
                    let lay = d.comment_doc.layout();
                    d.comment.update(cx, |t, cx| {
                        t.set_rich_text(&lay.text, lay.runs, lay.blocks, cx)
                    });
                }
                return;
            }
            _ => return,
        }
        self.refresh_comment_styles(cx);
    }
    pub(in crate::app) fn refresh_desc_styles(&mut self, cx: &mut Context<Self>) {
        let Some(d) = &self.detail else { return };
        let lay = d.rich.layout();
        d.desc.update(cx, |t, cx| {
            t.set_styles(&lay.text, lay.runs, lay.blocks, cx)
        });
    }
    pub(in crate::app) fn refresh_comment_styles(&mut self, cx: &mut Context<Self>) {
        let Some(d) = &self.detail else { return };
        let lay = d.comment_doc.layout();
        d.comment.update(cx, |t, cx| {
            t.set_styles(&lay.text, lay.runs, lay.blocks, cx)
        });
    }
    /// Caret of the description editor as a char offset (presence), if it has focus.
    pub(in crate::app) fn desc_cursor_chars(&self, cx: &App) -> Option<u32> {
        let d = self.detail.as_ref()?;
        let i = d.desc.read(cx);
        let off = i.cursor_offset();
        Some(i.text().get(..off)?.chars().count() as u32)
    }
    pub(in crate::app) fn schedule_desc_flush(&mut self, cx: &mut Context<Self>) {
        let Some(d) = &mut self.detail else { return };
        d.desc_gen += 1;
        let gen_ = d.desc_gen;
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(ui::motion::TEXT_FLUSH_DEBOUNCE)
                .await;
            let _ = this.update(cx, |t, cx| {
                if t.detail.as_ref().is_some_and(|d| d.desc_gen == gen_) {
                    t.flush_desc(cx);
                }
            });
        })
        .detach();
    }
    /// People and issues offered by `@` in the editors.
    pub fn mention_candidates(&self) -> Vec<MentionCandidate> {
        use model::richtext::{Mention, MentionKind};
        let mut v: Vec<MentionCandidate> = self
            .lookup
            .users
            .iter()
            .map(|(id, u)| MentionCandidate {
                label: u.name.clone(),
                sub: if u.is_agent {
                    "agent".into()
                } else {
                    "member".into()
                },
                mention: Mention {
                    kind: MentionKind::User,
                    id: *id,
                },
            })
            .collect();
        v.sort_by(|a, b| a.label.cmp(&b.label));
        let issues: Vec<MentionCandidate> = self.sync.read(|c| {
            c.pool
                .all(ModelKind::Issue)
                .take(400)
                .map(|r| MentionCandidate {
                    label: self.lookup.identifier(r),
                    sub: r.str("title").to_string(),
                    mention: Mention {
                        kind: MentionKind::Issue,
                        id: r.id,
                    },
                })
                .collect()
        });
        v.extend(issues);
        v
    }
    /// Draw collaborators' carets (presence) inside the description.
    pub fn refresh_remote_cursors(&mut self, cx: &mut Context<Self>) {
        let Some(d) = &self.detail else { return };
        let cursors = match &d.demo_cursors {
            Some(c) => c.clone(),
            None => self
                .sync
                .presence_for(d.id)
                .into_iter()
                .filter(|p| p.user_id != self.me)
                .filter_map(|p| {
                    Some(RemoteCursor {
                        offset: d.rich.byte_of(p.cursor? as usize),
                        name: self.lookup.user_name(p.user_id),
                    })
                })
                .collect(),
        };
        d.desc.update(cx, |t, cx| t.set_remote_cursors(cursors, cx));
    }
    pub fn flush_desc(&mut self, cx: &mut Context<Self>) {
        let Some(d) = &mut self.detail else { return };
        if d.desc_pending.is_empty() {
            return;
        }
        let id = d.id;
        let ops: Vec<Op> = d
            .desc_pending
            .drain(..)
            .map(|u| Op::LoroUpdate {
                model: ModelKind::Issue,
                id,
                field: "description".into(),
                update: u,
            })
            .collect();
        self.mutate(ops, cx);
    }
}
