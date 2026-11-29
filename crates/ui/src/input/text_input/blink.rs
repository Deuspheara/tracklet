//! The caret blinks while its field has the keyboard and stays lit while the text or the caret
//! moves. With reduced motion it does not blink (captures and tests see it lit).
//! Owns: `Blink`, `TextInput::blink`.
use super::*;
use crate::motion;
use gpui::Task;

/// Where the cycle is, and what the caret was doing when it began.
#[derive(Default)]
pub(in crate::input) struct Blink {
    pub(in crate::input) dark: bool,
    at: (usize, usize),
    cycle: Option<Task<()>>,
}

impl TextInput {
    /// Called as the field renders: start, restart or stop the cycle.
    pub(super) fn blink(&mut self, focused: bool, cx: &mut Context<Self>) {
        if !focused || motion::reduce_motion() {
            self.blink = Blink::default();
            return;
        }
        let at = (self.cursor_offset(), self.content.len());
        if self.blink.cycle.is_some() && self.blink.at == at {
            return;
        }
        let cycle = cx.spawn(async move |input, cx| {
            loop {
                cx.background_executor().timer(motion::CARET_BLINK).await;
                let turned = input.update(cx, |input, cx| {
                    input.blink.dark = !input.blink.dark;
                    cx.notify();
                });
                if turned.is_err() {
                    break;
                }
            }
        });
        self.blink = Blink {
            dark: false,
            at,
            cycle: Some(cycle),
        };
    }
}
