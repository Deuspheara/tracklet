//! Every status update of every project and initiative, as one feed.
//!
//! Owns: `PulseItem`, `PulseSource`, `pulse_items`.
//! Not allowed: rendering or mutation.
use model::*;
use sync_client::ClientCore;
use uuid::Uuid;

/// What an update is about.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PulseSource {
    Project(Uuid),
    Initiative(Uuid),
}

#[derive(Clone, Debug)]
pub struct PulseItem {
    pub id: Uuid,
    pub source: PulseSource,
    pub name: String,
    /// The source's colour, as stored.
    pub color: String,
    pub author: Uuid,
    /// 0 on track, 1 at risk, 2 off track.
    pub health: i64,
    pub body: String,
    pub at: i64,
}

/// Newest first. Updates of what is archived or gone are left out.
pub fn pulse_items(core: &ClientCore) -> Vec<PulseItem> {
    let sources = [
        (ModelKind::ProjectUpdate, ModelKind::Project, "project_id"),
        (
            ModelKind::InitiativeUpdate,
            ModelKind::Initiative,
            "initiative_id",
        ),
    ];
    let mut out = vec![];
    for (update, subject, field) in sources {
        for r in core.pool.all(update) {
            let Some(s) = r
                .id_field(field)
                .and_then(|id| core.pool.get(subject, id))
                .filter(|s| s.get("archived_at").is_none_or(Value::is_null))
            else {
                continue;
            };
            out.push(PulseItem {
                id: r.id,
                source: if subject == ModelKind::Project {
                    PulseSource::Project(s.id)
                } else {
                    PulseSource::Initiative(s.id)
                },
                name: s.str("name").into(),
                color: s.str("color").into(),
                author: r.id_field("author_id").unwrap_or_default(),
                health: r.int("health"),
                body: r.str("body").into(),
                at: r.int("created_at"),
            });
        }
    }
    out.sort_by_key(|u| (std::cmp::Reverse(u.at), u.id));
    out
}
