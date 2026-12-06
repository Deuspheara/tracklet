//! Capture states of the issue detail (`--route issue --state <name>`): pickers, relations, sub-issue
//! composer, actions menu, comment threads, reactions, the emoji picker and GitHub links. Data is created through the real actions.
//!
//! Owns: `issue_state`. Called from `routes`. Not allowed: window creation or saving.
use crate::app::{PickerKind, RelKind, Tracklet};
use crate::data::today;
use gpui::Window;
use model::{Entity as _, Reaction, reaction_id, richtext};
use uuid::Uuid;

/// Issue ids of the default scene next to the opened one (1000).
fn others(t: &Tracklet) -> Vec<Uuid> {
    let open = t.detail.as_ref().map(|d| d.id);
    t.sync.read(|c| {
        let mut v: Vec<(String, Uuid)> = c
            .pool
            .all(model::ModelKind::Issue)
            .filter(|r| Some(r.id) != open)
            .map(|r| (r.str("sort_key").to_string(), r.id))
            .collect();
        v.sort();
        v.into_iter().map(|x| x.1).collect()
    })
}

/// Reactions from several people on the description and on the oldest comment, which it returns.
fn reacted_thread(
    t: &mut Tracklet,
    open: Uuid,
    window: &mut Window,
    cx: &mut gpui::Context<Tracklet>,
) -> Option<Uuid> {
    // Without the description editor focused, the capture shows no caret.
    window.focus(&t.focus, cx);
    let root = t.sync.read(|c| {
        c.pool
            .by_index(model::ModelKind::Comment, "issue_id", open)
            .min_by_key(|r| (r.int("created_at"), r.id))
            .map(|r| r.id)
    })?;
    let mut people: Vec<Uuid> = t.lookup.users.keys().copied().collect();
    people.sort();
    people.retain(|u| *u != t.me);
    let team = t.sync.read(|c| {
        c.pool
            .get(model::ModelKind::Issue, open)
            .and_then(|r| r.id_field("team_id"))
    })?;
    // (comment, emoji, other people, mine too)
    let wanted = [
        (None, "👍", 3, true),
        (None, "🎉", 1, false),
        (None, "👀", 2, false),
        (Some(root), "🚀", 2, true),
        (Some(root), "❤️", 1, false),
    ];
    for (at, (comment, emoji, others, mine)) in wanted.into_iter().enumerate() {
        let me = mine.then_some(t.me);
        let ops: Vec<protocol::Op> = people
            .iter()
            .copied()
            .take(others)
            .chain(me)
            .map(|user| {
                let row = Reaction {
                    id: reaction_id(user, open, comment, emoji),
                    team_id: team,
                    issue_id: open,
                    comment_id: comment,
                    user_id: user,
                    emoji: emoji.into(),
                    created_at: at as i64,
                };
                protocol::Op::Insert {
                    model: model::ModelKind::Reaction,
                    id: row.id,
                    fields: row.to_fields(),
                }
            })
            .collect();
        t.mutate(ops, cx);
    }
    Some(root)
}

/// Apply one issue state; false when `state` is not one of ours.
pub(super) fn issue_state(
    t: &mut Tracklet,
    state: &str,
    window: &mut Window,
    cx: &mut gpui::Context<Tracklet>,
) -> bool {
    let Some(open) = t.detail.as_ref().map(|d| d.id) else {
        return false;
    };
    match state {
        "date-picker" => {
            t.set_due_date(&[open], Some(today() + 2), cx);
            t.open_picker(PickerKind::Due, window, cx);
        }
        "date-picker-typed" => {
            t.open_picker(PickerKind::Due, window, cx);
            if let Some(p) = &t.picker {
                p.input.update(cx, |i, cx| i.set_text("next month", cx));
            }
        }
        "estimate-picker" => {
            t.set_estimate(&[open], Some(5), cx);
            t.open_picker(PickerKind::Estimate, window, cx);
        }
        "relations" => {
            let o = others(t);
            if o.len() >= 4 {
                t.add_relation(open, o[0], RelKind::Blocks, cx);
                t.add_relation(open, o[1], RelKind::BlockedBy, cx);
                t.add_relation(open, o[2], RelKind::Related, cx);
                t.add_relation(open, o[3], RelKind::Duplicate, cx);
            }
            t.set_due_date(&[open], Some(today() - 1), cx);
            t.set_estimate(&[open], Some(3), cx);
        }
        "duplicate" => {
            if let Some(original) = others(t).first() {
                t.add_relation(open, *original, RelKind::Duplicate, cx);
            }
        }
        "blocks" | "blocks-comment" => {
            super::block_states::blocks_state(t, open, state == "blocks-comment", cx);
            window.focus(&t.focus, cx);
        }
        "sub-composer" => {
            let o = others(t);
            for (i, title) in ["Draft the API shape", "Write the migration"]
                .iter()
                .enumerate()
            {
                let _ = i;
                t.create_sub_issue(open, title, cx);
            }
            if let Some(c) = o.first() {
                t.set_parent(&[*c], Some(open), cx);
            }
            t.open_sub_composer(window, cx);
            if let Some(d) = &t.detail {
                d.sub_input
                    .update(cx, |i, cx| i.set_text("Review with design", cx));
            }
        }
        "issue-menu" => t.open_issue_menu(window, cx),
        "github" | "github-activity" => {
            super::github::linked_issue(t, open, window, cx);
            if let Some(d) = t.detail.as_ref().filter(|_| state == "github-activity") {
                d.scroll.scroll_to_bottom();
            }
        }
        "branches" => super::github::worked_issue(t, open, window, cx),
        "description-history" | "description-version" => {
            let dialog = state == "description-version";
            super::description_states::edited_issue(t, open, dialog, window, cx);
        }
        "gitlab" | "gitlab-activity" => {
            super::github::gitlab_issue(t, open, window, cx);
            if let Some(d) = t.detail.as_ref().filter(|_| state == "gitlab-activity") {
                d.scroll.scroll_to_bottom();
            }
        }
        "reactions" => {
            reacted_thread(t, open, window, cx);
        }
        "reaction-picker" => {
            reacted_thread(t, open, window, cx);
            t.open_reaction_picker(None, crate::app::ISSUE_REACTION_ANCHOR, window, cx);
        }
        "reaction-search" => {
            let comment = reacted_thread(t, open, window, cx);
            if let Some(c) = comment {
                t.open_reaction_picker(Some(c), format!("react-row-{c}"), window, cx);
            }
            if let Some(p) = t.detail.as_ref().and_then(|d| d.reaction_picker.as_ref()) {
                p.picker.update(cx, |p, cx| p.set_query("heart", cx));
            }
        }
        // A ticket as an agent writes it: comments in markdown, and a description stored before
        // markdown was converted.
        "markdown" => {
            let report = "## Done in `4833734`\nFields **select by word**; see [the notes](https://example.test).\n\n- [x] double click\n- [ ] right-click menu\n    - copy\n\n> Checked on a Mac.\n\n```\njust check-ids\n```";
            t.add_comment_body(open, model::markdown::from_markdown(report), None, cx);
            t.add_comment_body(
                open,
                richtext::from_plain("## Old comment\n- stored as **plain** text"),
                None,
                cx,
            );
            if let Some(d) = &mut t.detail {
                d.scroll.scroll_to_bottom();
            }
        }
        // Cards of links to Figma, Loom and YouTube under comments (TRK-234), as the server would
        // answer; a link without a preview stays plain.
        "link-previews" => link_previews(t, open, cx),
        "comments" => {
            let body = |s: &str| richtext::from_plain(s);
            let root = t.add_comment_body(
                open,
                body("Ship the flag behind a rollout first, then ramp."),
                None,
                cx,
            );
            if let Some(r) = root {
                t.add_comment_body(
                    open,
                    body("Agreed. I will wire the ramp config today."),
                    Some(r),
                    cx,
                );
                t.add_comment_body(
                    open,
                    body("Thanks! Ping me when it is in staging."),
                    Some(r),
                    cx,
                );
            }
            t.add_comment_body(
                open,
                body("Separate note: the mobile client needs the flag too."),
                None,
                cx,
            );
            if let Some(d) = &mut t.detail {
                d.scroll.scroll_to_bottom();
            }
            t.start_reply(root.unwrap_or_default(), window, cx);
        }
        _ => return false,
    }
    true
}

/// Two comments with links, and the previews the server would give for them.
fn link_previews(t: &mut Tracklet, open: Uuid, cx: &mut gpui::Context<Tracklet>) {
    use crate::services::link_previews::{LinkPreview, Shown, decode, keep};
    let loom = "https://www.loom.com/share/checkout-walkthrough";
    let figma = "https://www.figma.com/file/k3y/Checkout?node-id=12";
    let video = "https://youtu.be/talk";
    let workspace = crate::api_client::ApiClient::from_sync(&t.sync).workspace;
    let thumbnail = decode(include_bytes!("../../../assets/fixture-attachment.png").to_vec());
    let card = |n: u128,
                provider: &str,
                name: &str,
                kind: &str,
                title: Option<&str>,
                author: Option<&str>| {
        LinkPreview {
            id: Uuid::from_u128(0x11c0 + n),
            provider: provider.into(),
            provider_name: name.into(),
            kind: kind.into(),
            title: title.map(str::to_string),
            author: author.map(str::to_string),
            has_thumbnail: n != 2,
        }
    };
    keep(
        cx,
        (workspace, loom.into()),
        Shown::Card(
            card(
                1,
                "loom",
                "Loom",
                "video",
                Some("Checkout walk-through"),
                Some("Maya Chen"),
            ),
            thumbnail.clone(),
        ),
    );
    keep(
        cx,
        (workspace, figma.into()),
        Shown::Card(
            card(
                2,
                "figma",
                "Figma",
                "design",
                Some("Checkout — delivery date"),
                None,
            ),
            None,
        ),
    );
    keep(cx, (workspace, video.into()), Shown::Plain);
    t.add_comment_body(
        open,
        model::markdown::from_markdown(&format!(
            "Recorded the flow: {loom}\n\nThe mockup is in [Figma]({figma}), and the talk is {video}."
        )),
        None,
        cx,
    );
    t.add_comment_body(
        open,
        richtext::from_plain(
            "Docs: https://github.com/tavren/tracklet/pull/74 (no card for other sites)",
        ),
        None,
        cx,
    );
    if let Some(d) = &mut t.detail {
        d.scroll.scroll_to_bottom();
    }
}
