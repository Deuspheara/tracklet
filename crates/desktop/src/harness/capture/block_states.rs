//! Capture states `blocks`, `blocks-comment` and `blocks-menu` of the issue detail: a table, a
//! collapsible section, a diagram, a link card and an inline image.
//!
//! Owns: `blocks_state`. Called from `issue_states`. Not allowed: window creation or saving.
use crate::app::Tracklet;
use model::{Attachment, Entity as _, ModelKind, Value};
use protocol::Op;
use uuid::Uuid;

fn markdown(image: Uuid) -> String {
    format!(
        "The rollout, step by step.\n\n| Step | Owner | State |\n| --- | --- | --- |\n\
         | Flag | Ada | **Done** |\n| Ramp to 10% | Grace | Next |\n\n>>> Why a flag first\n\
         >>| A bad release can be switched off without a deploy.\n\n```mermaid\ngraph LR\n  \
         A[Merge] --> B{{Healthy?}}\n  B -->|yes| C(Ramp)\n  B -->|no| D[Revert]\n```\n\n\
         https://github.com/acme/app/pull/128\n\n![The settings screen](attachment:{image}#50)\n\
         After the picture."
    )
}

/// Attach the fixture picture to `issue` and show every kind of block.
pub(super) fn blocks_state(
    t: &mut Tracklet,
    issue: Uuid,
    comment: bool,
    cx: &mut gpui::Context<Tracklet>,
) {
    let found = t.sync.read(|c| {
        let r = c.pool.get(ModelKind::Issue, issue)?;
        Some((
            r.id_field("team_id")?,
            match r.get("description") {
                Some(Value::Bytes(b)) => b.clone(),
                _ => vec![],
            },
        ))
    });
    let Some((team, description)) = found else {
        return;
    };
    let image = t.sync.with_core(|c| c.new_id());
    let row = Attachment {
        id: image,
        team_id: team,
        issue_id: issue,
        filename: "settings.png".into(),
        size: 48_000,
        content_type: "image/png".into(),
        s3_key: "fixtures/mockup.png".into(),
        creator_id: t.me,
        created_at: 0,
    };
    t.mutate(
        vec![Op::Insert {
            model: ModelKind::Attachment,
            id: image,
            fields: row.to_fields(),
        }],
        cx,
    );
    let text = markdown(image);
    if comment {
        t.add_comment_body(issue, model::markdown::from_markdown(&text), None, cx);
        if let Some(d) = &mut t.detail {
            d.scroll.scroll_to_bottom();
        }
        return;
    }
    let update = model::markdown::replace_markdown(&description, &text);
    t.mutate(
        vec![Op::LoroUpdate {
            model: ModelKind::Issue,
            id: issue,
            field: "description".into(),
            update,
        }],
        cx,
    );
}
