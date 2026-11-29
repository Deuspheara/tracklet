//! Debug overlay: frame time, pool counts and sync state (toggled with the debug action).
//!
//! Owns: `Tracklet::render_debug_panel`.
//! Entry points: `debug_panel` (called from `root_view`).
//! Depends on: `sync` stats.
use super::*;

impl Tracklet {
    /// Debug panel.
    pub(crate) fn render_debug_panel(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let s = &self.status;
        let line = |k: &str, v: String| {
            div()
                .flex()
                .justify_between()
                .gap(px(16.))
                .child(div().text_color(t.colors.faint).child(k.to_string()))
                .child(div().child(v))
        };
        div()
            .absolute()
            .right(px(12.))
            .bottom(px(12.))
            .w(px(250.))
            .p(px(10.))
            .rounded(t.radii.lg)
            .bg(t.colors.raised)
            .border_1()
            .border_color(t.colors.border)
            .shadow_lg()
            .text_size(t.text.small)
            .flex()
            .flex_col()
            .gap(px(2.))
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .pb(px(4.))
                    .child("Sync debug"),
            )
            .child(line("connection", format!("{:?}", s.conn)))
            .child(line("last_sync_id", s.cursor.to_string()))
            .child(line("outbox", s.pending.to_string()))
            .child(line("in flight", s.inflight.to_string()))
            .child(line(
                "delta p50 / p95",
                format!(
                    "{} / {} ms",
                    s.p50_ms.map_or("–".into(), |v| v.to_string()),
                    s.p95_ms.map_or("–".into(), |v| v.to_string())
                ),
            ))
            .child(line("frame", format!("{:.1} ms", self.frame_ms)))
            .child({
                let (p50, p95, p99, dropped) =
                    crate::frames::summary(&crate::frames::snapshot(), 8.4);
                line(
                    "frames p50/95/99",
                    format!("{p50:.1}/{p95:.1}/{p99:.1} ms · {dropped} slow"),
                )
            })
            .child(line("reconnects", s.reconnects.to_string()))
            .child(line("bootstraps", s.bootstraps.to_string()))
            .child(line("issues in view", self.issue_count.to_string()))
            .when_some(s.last_error.clone(), |d, e| {
                d.child(
                    div()
                        .text_color(t.colors.danger)
                        .overflow_hidden()
                        .max_h(px(30.))
                        .child(e),
                )
            })
            .into_any_element()
    }
}
