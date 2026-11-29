//! Capture routes `documents` and `document` (`--state history`): a few documents written
//! through the real actions, one with comments and kept versions.
//!
//! Owns: `documents_route`. Called from `routes`. Not allowed: window creation or saving.
use crate::app::{DocHome, DocPanel, Tracklet};
use crate::data::{View, display_now_ms};
use gpui::Window;
use model::{DocumentVersion, Entity as _, LoroBytes, ModelKind, markdown};
use protocol::Op;

const TEXT: &str = "## Goal\nShip the rollout without a risky deploy.\n\n## Plan\n- [x] Flag\n\
- [ ] Ramp to **10%**\n- [ ] Ramp to everyone\n\n| Step | Owner |\n| --- | --- |\n| Flag | Ada |\n\
| Ramp | Grace |\n\n> Revert if error rates double.";

pub(super) fn documents_route(
    t: &mut Tracklet,
    route: &str,
    state: Option<&str>,
    window: &mut Window,
    cx: &mut gpui::Context<Tracklet>,
) {
    let team = t.lookup.teams.first().map(|x| x.id);
    let project = t.lookup.projects.first().map(|p| p.id);
    let home = DocHome {
        team,
        project,
        issue: None,
    };
    let mut first = None;
    for (title, template) in [
        ("Rollout plan", false),
        ("Architecture notes", false),
        ("Meeting notes", true),
    ] {
        t.create_document(home, None, window, cx);
        let Some(id) = t.doc.as_ref().map(|d| d.id) else {
            return;
        };
        if let Some(d) = &t.doc {
            d.title.update(cx, |i, cx| i.set_text(title, cx));
        }
        let content = t.sync.read(|c| {
            c.pool
                .get(ModelKind::Document, id)
                .map(|r| match r.get("content") {
                    Some(model::Value::Bytes(b)) => b.clone(),
                    _ => vec![],
                })
        });
        let update = markdown::replace_markdown(&content.unwrap_or_default(), TEXT);
        t.mutate(
            vec![
                Op::Update {
                    model: ModelKind::Document,
                    id,
                    fields: model::Fields::from([(
                        "title".to_string(),
                        model::Value::Str(title.into()),
                    )]),
                },
                Op::LoroUpdate {
                    model: ModelKind::Document,
                    id,
                    field: "content".into(),
                    update,
                },
            ],
            cx,
        );
        if template {
            t.set_document_template(id, true, cx);
        }
        first.get_or_insert(id);
    }
    t.toasts.clear();
    let Some(id) = first else { return };
    if route == "documents" {
        t.set_view(View::Documents(None), window, cx);
        return;
    }
    t.set_view(View::Document(id), window, cx);
    // Two comments on passages, one answered.
    for (quote, said) in [
        (
            "without a risky deploy",
            "Do we need the flag for the mobile app too?",
        ),
        (
            "error rates double",
            "Let us write down the baseline first.",
        ),
    ] {
        let found = t.doc.as_ref().and_then(|d| {
            let body = d.body.read(cx);
            body.text().find(quote).map(|at| at..at + quote.len())
        });
        if let (Some(range), Some(d)) = (found, &t.doc) {
            d.body.update(cx, |i, cx| i.select(range, cx));
        }
        t.quote_selection(window, cx);
        if let Some(d) = &t.doc {
            d.comment.update(cx, |i, cx| i.set_text(said, cx));
        }
        t.submit_document_comment(cx);
    }
    // Versions as the server keeps them.
    let ops: Vec<Op> = [(3, "Rollout"), (26, "Rollout plan")]
        .into_iter()
        .map(|(hours, title)| {
            let vid = t.sync.with_core(|c| c.new_id());
            let row = DocumentVersion {
                id: vid,
                team_id: team,
                document_id: id,
                title: title.into(),
                content: LoroBytes(markdown::from_markdown(TEXT)),
                author_id: t.me,
                created_at: display_now_ms() - hours * 3_600_000,
            };
            Op::Insert {
                model: ModelKind::DocumentVersion,
                id: vid,
                fields: row.to_fields(),
            }
        })
        .collect();
    t.mutate(ops, cx);
    if let Some(d) = &mut t.doc {
        d.body.update(cx, |i, cx| i.select(0..0, cx));
        if state == Some("history") {
            d.panel = DocPanel::History;
        }
    }
    window.focus(&t.focus, cx);
}
