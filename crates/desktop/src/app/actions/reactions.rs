//! Emoji reactions: toggle mine on the issue or a comment, and the emoji picker that adds them.
//! Owns: `impl Tracklet` methods for this concern, the session's picked emoji. Entry points:
//! toggle_reaction(_from_ui), open_reaction_picker, close_reaction_picker, reaction_picker,
//! reaction_issue, my_reactions_on. The picker belongs to the open issue, else the inbox preview.
//! Invariant: only the viewer's own rows are written, under `reaction_id`, so a toggle made
//! twice (two devices, offline replay) is one reaction.
use crate::app::{ReactionPickerUi, Tracklet};
use crate::data::{View, recent_emoji};
use gpui::{AppContext as _, Context, Focusable as _, Global, SharedString, Window};
use model::Entity as _;
use model::*;
use protocol::Op;
use sync_client::runtime::now_ms;
use ui::{EmojiPicker, EmojiPickerEvent};
use uuid::Uuid;

/// Emoji picked since the app started, newest first (they stay "recent" once removed).
#[derive(Default)]
struct PickedEmoji(Vec<String>);
impl Global for PickedEmoji {}

impl Tracklet {
    /// Add my `emoji` to the issue (`comment` unset) or to one of its comments, or take it back.
    /// Applied at once, synced like any edit, and one undo step.
    pub fn toggle_reaction(
        &mut self,
        issue: Uuid,
        comment: Option<Uuid>,
        emoji: &str,
        cx: &mut Context<Self>,
    ) {
        let id = reaction_id(self.me, issue, comment, emoji);
        let (team, mine, target_alive) = self.sync.read(|c| {
            (
                c.pool
                    .get(ModelKind::Issue, issue)
                    .and_then(|r| r.id_field("team_id")),
                c.pool.get(ModelKind::Reaction, id).is_some(),
                comment.is_none_or(|c_id| c.pool.get(ModelKind::Comment, c_id).is_some()),
            )
        });
        let Some(team) = team.filter(|_| target_alive) else {
            return;
        };
        let op = if mine {
            Op::Delete {
                model: ModelKind::Reaction,
                id,
            }
        } else {
            let row = Reaction {
                id,
                team_id: team,
                issue_id: issue,
                comment_id: comment,
                user_id: self.me,
                emoji: emoji.to_string(),
                created_at: now_ms(),
            };
            Op::Insert {
                model: ModelKind::Reaction,
                id,
                fields: row.to_fields(),
            }
        };
        self.mutate(vec![op], cx);
    }

    /// Ids of my reactions on comment `comment`.
    pub(in crate::app) fn my_reactions_on(&self, comment: Uuid) -> Vec<Uuid> {
        let me = self.me;
        let mut ids: Vec<Uuid> = self.sync.read(|c| {
            c.pool
                .by_index(ModelKind::Reaction, "comment_id", comment)
                .filter(|r| r.id_field("user_id") == Some(me))
                .map(|r| r.id)
                .collect()
        });
        ids.sort();
        ids
    }

    /// Ops writing my reactions on issue `from` again on its replacement `to` in `team` (a team
    /// move copies the issue), and removing the originals so one undo restores them. Everyone
    /// else's are carried by the server, the only one allowed to write them.
    pub(in crate::app) fn move_reaction_ops(&self, from: Uuid, to: Uuid, team: Uuid) -> Vec<Op> {
        let me = self.me;
        let mut mine: Vec<Reaction> = self.sync.read(|c| {
            c.pool
                .by_index(ModelKind::Reaction, "issue_id", from)
                .filter(|r| r.id_field("user_id") == Some(me))
                .filter(|r| r.id_field("comment_id").is_none())
                .filter_map(|r| r.to_entity())
                .collect()
        });
        mine.sort_by_key(|r| r.id);
        let mut ops = vec![];
        for r in &mine {
            let id = reaction_id(me, to, None, &r.emoji);
            let copy = Reaction {
                id,
                team_id: team,
                issue_id: to,
                ..r.clone()
            };
            ops.push(Op::Insert {
                model: ModelKind::Reaction,
                id,
                fields: copy.to_fields(),
            });
        }
        ops.extend(mine.into_iter().map(|r| Op::Delete {
            model: ModelKind::Reaction,
            id: r.id,
        }));
        ops
    }

    /// The issue reactions apply to: the open one, else the one previewed in the inbox.
    pub(crate) fn reaction_issue(&self) -> Option<Uuid> {
        match &self.detail {
            Some(d) => Some(d.id),
            None if self.view == View::Inbox => {
                self.inbox_ui.sel.and_then(|n| self.inbox_issue_of(n))
            }
            None => None,
        }
    }

    /// The open emoji picker of the page showing.
    pub(crate) fn reaction_picker(&self) -> Option<&ReactionPickerUi> {
        match &self.detail {
            Some(d) => d.reaction_picker.as_ref(),
            None => self.inbox_ui.reaction_picker.as_ref(),
        }
    }

    fn take_reaction_picker(&mut self) -> Option<ReactionPickerUi> {
        self.detail
            .as_mut()
            .and_then(|d| d.reaction_picker.take())
            .or_else(|| self.inbox_ui.reaction_picker.take())
    }

    /// Open the emoji picker under the button recorded as `anchor`, reacting to the issue
    /// showing or to its comment `comment`.
    pub fn open_reaction_picker(
        &mut self,
        comment: Option<Uuid>,
        anchor: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(issue) = self.reaction_issue() else {
            return;
        };
        let me = self.me;
        let picked = cx
            .try_global::<PickedEmoji>()
            .map_or_else(Vec::new, |p| p.0.clone());
        let (recent, marked) = self.sync.read(|c| {
            let recent = recent_emoji(&picked, c.pool.all(ModelKind::Reaction), me);
            let marked: Vec<SharedString> = c
                .pool
                .by_index(ModelKind::Reaction, "issue_id", issue)
                .filter(|r| r.id_field("user_id") == Some(me))
                .filter(|r| r.id_field("comment_id") == comment)
                .map(|r| r.str("emoji").to_string().into())
                .collect();
            (recent, marked)
        });
        let recent = recent.into_iter().map(SharedString::from).collect();
        // Reopening while one is up keeps the focus that preceded the first.
        let prev = match self.take_reaction_picker() {
            Some(open) => open.prev,
            None => window.focused(cx),
        };
        let picker = cx.new(|cx| EmojiPicker::new(recent, marked, window, cx));
        let sub = cx.subscribe_in(
            &picker,
            window,
            move |this: &mut Self, from, ev: &EmojiPickerEvent, window, cx| {
                // A replaced picker may still report its own blur.
                let detail = this.detail.as_ref();
                let current = [
                    detail.and_then(|d| d.reaction_picker.as_ref()),
                    this.inbox_ui.reaction_picker.as_ref(),
                ]
                .into_iter()
                .flatten()
                .any(|p| p.picker == *from);
                if !current {
                    return;
                }
                this.close_reaction_picker(window, cx);
                if let EmojiPickerEvent::Pick(emoji) = ev {
                    this.remember_emoji(emoji, cx);
                    this.toggle_reaction_from_ui(issue, comment, emoji, window, cx);
                }
            },
        );
        window.focus(&picker.focus_handle(cx), cx);
        let open = ReactionPickerUi {
            issue,
            comment,
            anchor: anchor.into(),
            picker,
            prev,
            _sub: sub,
        };
        match &mut self.detail {
            Some(d) => d.reaction_picker = Some(open),
            None => self.inbox_ui.reaction_picker = Some(open),
        }
        cx.notify();
    }

    /// `toggle_reaction` from a chip or the picker. Removing the last reaction of an emoji
    /// removes the controls that may hold focus (its chip, a comment's chip row): focus then
    /// returns to the page, so shortcuts and ⌘Z keep working.
    pub(crate) fn toggle_reaction_from_ui(
        &mut self,
        issue: Uuid,
        comment: Option<Uuid>,
        emoji: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.toggle_reaction(issue, comment, emoji, cx);
        let kept = self.sync.read(|c| {
            c.pool
                .by_index(ModelKind::Reaction, "issue_id", issue)
                .any(|r| r.id_field("comment_id") == comment && same_emoji(r.str("emoji"), emoji))
        });
        if !kept {
            window.focus(&self.focus_handle(cx), cx);
        }
    }

    fn remember_emoji(&mut self, emoji: &str, cx: &mut Context<Self>) {
        let picked = &mut cx.default_global::<PickedEmoji>().0;
        picked.retain(|e| !same_emoji(e, emoji));
        picked.insert(0, emoji.to_string());
        picked.truncate(crate::data::RECENT_EMOJI);
    }

    /// Close the picker; focus goes back unless it already moved somewhere else.
    pub fn close_reaction_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(open) = self.take_reaction_picker() else {
            return;
        };
        if open.picker.read(cx).is_focused(window, cx) || window.focused(cx).is_none() {
            let back = open.prev.unwrap_or_else(|| self.focus_handle(cx));
            window.focus(&back, cx);
        }
        cx.notify();
    }
}
