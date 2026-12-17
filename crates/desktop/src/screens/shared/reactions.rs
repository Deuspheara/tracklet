//! Reaction chips under the description and on comments, their add button and the emoji picker
//! popover (issue detail and inbox preview).
//!
//! Owns: `ReactionBar`, `header_anchor`, `Tracklet::render_reaction_bar`, `add_reaction_button`,
//! `render_reaction_picker`.
//! Entry points: the above (content column, comment cards, detail root, inbox).
//! Depends on: `data::ReactionGroup`, `ui::{reaction_chip, EmojiPicker}`, `app::actions`.
use super::*;
use crate::data::{ReactionGroup, reaction_sentence};
use crate::i18n;
use gpui::SharedString;

/// What the emoji picker popover draws: the issue, the trigger key and the picker.
type Shown = Option<(Uuid, SharedString, gpui::Entity<ui::EmojiPicker>)>;

/// Trigger key of the add-reaction button in the header of comment `id`.
pub(crate) fn header_anchor(id: Uuid) -> String {
    format!("react-{id}")
}

/// The chips of one target (the issue, or one of its comments).
pub(crate) struct ReactionBar<'a> {
    pub issue: Uuid,
    pub comment: Option<Uuid>,
    pub groups: &'a [ReactionGroup],
}

// Enter / Space on a focused chip or add button (context `ReactionChip`, so the list bindings
// for the same keys do not run under it).
gpui::actions!(issue, [ToggleChip]);

impl Tracklet {
    /// One chip per emoji (click or Enter toggles mine; the tooltip says who reacted).
    pub(crate) fn render_reaction_bar(
        &self,
        bar: ReactionBar,
        l: &Lookup,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let ReactionBar {
            issue,
            comment,
            groups,
        } = bar;
        let target = comment.unwrap_or(issue);
        groups
            .iter()
            .map(|g| {
                let others: Vec<String> = g
                    .users
                    .iter()
                    .filter(|u| **u != self.me)
                    .map(|u| l.user_name(*u))
                    .collect();
                let what = ui::emoji_name(&g.emoji).unwrap_or(&g.emoji);
                let tip = reaction_sentence(g.mine, &others, what);
                let id: SharedString = format!("reaction-{target}-{}", g.emoji).into();
                let emoji = g.emoji.clone();
                let key = id.clone();
                let chip = reaction_chip(id.clone(), g.emoji.clone(), g.users.len(), g.mine, cx)
                    .key_context("ReactionChip")
                    .child(trigger_bounds(key.clone()))
                    .when(ui::probes_enabled(), |d| d.child(probe(key.to_string())))
                    .on_click(cx.listener({
                        let emoji = emoji.clone();
                        move |this, _: &ClickEvent, window, cx| {
                            this.toggle_reaction_from_ui(issue, comment, &emoji, window, cx)
                        }
                    }))
                    .on_action(cx.listener(move |this, _: &ToggleChip, window, cx| {
                        this.toggle_reaction_from_ui(issue, comment, &emoji, window, cx)
                    }))
                    .tooltip_with_shortcut(tip, None);
                chip.into_any_element()
            })
            .collect()
    }

    /// The smiley button opening the picker for `comment` (`None` = the issue); `anchor` must be
    /// unique per button.
    pub(crate) fn add_reaction_button(
        &self,
        anchor: impl Into<SharedString>,
        comment: Option<Uuid>,
        cx: &mut Context<Self>,
    ) -> ui::Button {
        let anchor: SharedString = anchor.into();
        let (a, b) = (anchor.clone(), anchor.clone());
        let shortcut = comment
            .is_none()
            .then(|| crate::keymap::shortcut_in("IssueDetail", "issue::AddReaction"))
            .flatten();
        icon_btn(anchor.clone(), "smile-plus", cx)
            .key_context("ReactionChip")
            .child(trigger_bounds(anchor))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.open_reaction_picker(comment, a.clone(), window, cx)
            }))
            .on_action(cx.listener(move |this, _: &ToggleChip, window, cx| {
                this.open_reaction_picker(comment, b.clone(), window, cx)
            }))
            .tooltip_with_shortcut(i18n::t(i18n::MAC_SERVICES_ADD_REACTION), shortcut)
    }

    /// The emoji picker, while open, anchored under the button that opened it; once closed it
    /// is drawn a little longer, fading, unless the issue changed.
    pub(crate) fn render_reaction_picker(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        const KEY: &str = "reaction-picker";
        let live = self
            .reaction_picker()
            .map(|o| (o.issue, o.anchor.clone(), o.picker.clone()));
        shared::presence::remember(KEY, live.is_some().then_some(&live));
        if live.is_some() {
            return self.reaction_popover(live, cx);
        }
        let held = std::cell::RefCell::new(Shown::None);
        self.render_ghost(
            KEY,
            ui::motion::EXIT_FAST,
            cx,
            |_, state| *held.borrow_mut() = state,
            |_| held.borrow_mut().take(),
            |this, cx| {
                let shown = held.borrow().clone();
                let issue = shown.as_ref().map(|s| s.0);
                if this.reaction_issue() != issue {
                    return None;
                }
                let picker = this.reaction_popover(shown, cx);
                if picker.is_some() {
                    shared::popover::note_faded(KEY);
                }
                picker
            },
        )
    }

    fn reaction_popover(&self, shown: Shown, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (_, anchor, picker) = shown?;
        let target = shared::popover::trigger(cx, &anchor)?;
        Some(
            anchored_popover(
                "reaction-picker",
                target,
                popover_shell(EMOJI_PICKER_W, cx).child(picker),
            )
            .esc_dismisses(false)
            .on_dismiss(shared::popover::dismiss_with(cx, |this, window, cx| {
                this.close_reaction_picker(window, cx)
            }))
            .into_any_element(),
        )
    }
}
