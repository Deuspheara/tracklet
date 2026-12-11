//! Timeline bar dragging: move a project's dates or resize either end, snapped to days or weeks.
//! Owns: `TlDrag`, `DragMode`, `snap_days`, `begin_tl_drag`, `finish_tl_drag`.
//! The dates update optimistically (`Tracklet::mutate`) when the mouse is released; while dragging the
//! timeline shows `TlDrag::dates` for the dragged row.
use super::*;
use crate::i18n;

/// What the drag changes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum DragMode {
    Move,
    ResizeStart,
    ResizeEnd,
}

/// A bar drag in progress.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TlDrag {
    pub id: Uuid,
    pub mode: DragMode,
    /// Window x where the drag started and the horizontal travel so far (logical px).
    pub x0: f32,
    pub dx: f32,
    /// Dates when the drag started (days since epoch).
    pub start: i64,
    pub target: i64,
}

/// Round `days` to the snap grid: whole days, or whole weeks when `week` is set.
pub(crate) fn snap_days(days: f32, week: bool) -> i64 {
    if week {
        (days / 7.).round() as i64 * 7
    } else {
        days.round() as i64
    }
}

impl TlDrag {
    /// Day offset of the drag at `ppd` px per day.
    pub fn delta(&self, ppd: f32, week: bool) -> i64 {
        snap_days(self.dx / ppd, week)
    }
    /// Dates after the drag; a bar always spans at least one day.
    pub fn dates(&self, ppd: f32, week: bool) -> (i64, i64) {
        let d = self.delta(ppd, week);
        match self.mode {
            DragMode::Move => (self.start + d, self.target + d),
            DragMode::ResizeStart => ((self.start + d).min(self.target - 1), self.target),
            DragMode::ResizeEnd => (self.start, (self.target + d).max(self.start + 1)),
        }
    }
}

impl Zoom {
    /// Quarter and year zoom snap to weeks, closer zooms to days.
    pub(crate) fn snaps_to_week(self) -> bool {
        matches!(self, Zoom::Quarter | Zoom::Year)
    }
}

impl Tracklet {
    /// Start dragging a bar (called on mouse down).
    pub(crate) fn begin_tl_drag(
        &mut self,
        id: Uuid,
        mode: DragMode,
        x: f32,
        start: i64,
        target: i64,
        cx: &mut Context<Self>,
    ) {
        self.proj.tl_drag = Some(TlDrag {
            id,
            mode,
            x0: x,
            dx: 0.,
            start,
            target,
        });
        cx.notify();
    }

    /// Mouse up: commit the dates, or open the project when the bar did not move.
    pub(crate) fn finish_tl_drag(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(d) = self.proj.tl_drag.take() else {
            return;
        };
        let z = self.proj.zoom;
        let (s, e) = d.dates(z.ppd(), z.snaps_to_week());
        if d.dx.abs() < 3. {
            self.open_project(d.id, window, cx);
            return;
        }
        if (s, e) != (d.start, d.target) {
            let mut f = Fields::new();
            f.insert("start_date".into(), Value::Int(s));
            f.insert("target_date".into(), Value::Int(e));
            self.mutate(
                vec![Op::Update {
                    model: ModelKind::Project,
                    id: d.id,
                    fields: f,
                }],
                cx,
            );
            self.toasts.push((
                i18n::fill(
                    &i18n::fill(i18n::t(i18n::MAC_PROJECTS_DATES_SET), "start", fmt_day(s)),
                    "end",
                    fmt_day(e),
                ),
                Instant::now(),
            ));
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drag(mode: DragMode, dx: f32) -> TlDrag {
        TlDrag {
            id: Uuid::nil(),
            mode,
            x0: 0.,
            dx,
            start: 100,
            target: 130,
        }
    }

    #[test]
    fn snaps_to_days_and_weeks() {
        assert_eq!(snap_days(2.4, false), 2);
        assert_eq!(snap_days(-2.6, false), -3);
        assert_eq!(snap_days(4., true), 7);
        assert_eq!(snap_days(3., true), 0);
        assert_eq!(snap_days(-10., true), -7);
    }

    #[test]
    fn move_shifts_both_ends() {
        // 36 px per day at week zoom
        assert_eq!(drag(DragMode::Move, 72.).dates(36., false), (102, 132));
        // 2.5 px per day, snapped to weeks: 40px = 16 days -> 14
        assert_eq!(drag(DragMode::Move, 40.).dates(2.5, true), (114, 144));
    }

    #[test]
    fn resize_keeps_at_least_one_day() {
        assert_eq!(
            drag(DragMode::ResizeStart, 36. * 50.).dates(36., false),
            (129, 130)
        );
        assert_eq!(
            drag(DragMode::ResizeEnd, -36. * 50.).dates(36., false),
            (100, 101)
        );
        assert_eq!(
            drag(DragMode::ResizeEnd, 36. * 3.).dates(36., false),
            (100, 133)
        );
    }
}
