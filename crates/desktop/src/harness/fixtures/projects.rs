//! Scenes `roadmap-*`: the project timeline.
//!
//! Owns: `roadmap_ref`.
use super::builders::*;
use model::*;

/// Dates are fixed around Jul 22 2025: Tidal, Cedar, Harbormap
/// with the planned dates of the timeline bars. Project order in `Ids.projects`: Harbormap, Cedar, Tidal.
pub(super) fn roadmap_ref(rows: &mut [Row], k: &Ids) {
    use ModelKind as M;
    // (project idx, summary, state, start, target) as epoch days.
    for (i, summary, state, start, target) in [
        (
            0usize,
            "Shared calendar prototype and 2 venues",
            1i64,
            20_332i64,
            20_362i64,
        ),
        (1, "Quiet-time suggestions", 4, 20_305, 20_332),
        (2, "First venue overview", 0, 20_290, 20_300),
    ] {
        let p = k.projects[i];
        set(rows, M::Project, p, "summary", Value::Str(summary.into()));
        set(rows, M::Project, p, "state", Value::Int(state));
        set(rows, M::Project, p, "start_date", Value::Int(start));
        set(rows, M::Project, p, "target_date", Value::Int(target));
        set(rows, M::Project, p, "lead_id", Value::Id(k.me));
        // Displayed project priority = most urgent issue: Tidal urgent, the others medium.
        let prio = if i == 2 { 1 } else { 3 };
        for r in rows.iter_mut() {
            if r.model == M::Issue && r.id_field("project_id") == Some(p) {
                r.fields.insert("priority".into(), Value::Int(prio));
            }
        }
    }
}
