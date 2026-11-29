//! Cycles: manual "roll over" command (palette) on top of the automation job.
//! Owns: `impl Tracklet` methods for this concern. Entry points: roll_over_cycles.
//! The rules and the daily job live in `screens/cycles/{automation,job}.rs`.
use crate::app::Tracklet;
use gpui::Context;

impl Tracklet {
    /// Palette command: run the cycle automation once (creates missing cycles, rolls unfinished
    /// issues of ended cycles over to the next one). Teams without a rule only roll over into
    /// cycles that already exist, so a workspace never loses issues to a missing cycle.
    pub fn roll_over_cycles(&mut self, cx: &mut Context<Self>) {
        self.run_cycle_job(true, cx);
    }
}
