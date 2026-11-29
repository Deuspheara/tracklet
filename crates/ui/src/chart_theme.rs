//! Chart colour tokens: the series colours of data marks, one set per theme.
//!
//! Owns: `ChartColors`, `Theme::chart`. The categorical order is colour-vision safe on adjacent
//! marks and the priority ramp is one hue, monotone in lightness; both sets were checked against
//! the app's canvas in each mode. Values never go in text: labels use the text tokens, a mark or
//! swatch beside them carries identity.
//! Entry points: `theme(cx).chart()`.
//! Not allowed: knowing what a series stands for (screens map their entities to slots).
use crate::theme::{Mode, Theme};
use gpui::{Hsla, rgb};

/// Number of categorical series colours; further series fold into "Other".
pub const CHART_SERIES: usize = 8;

/// Colours of chart marks in one theme.
#[derive(Clone, Copy, Debug)]
pub struct ChartColors {
    /// Categorical slots, always taken in this order, never cycled.
    pub series: [Hsla; CHART_SERIES],
    /// Ordinal ramp, strongest step first (urgent .. low).
    pub ramp: [Hsla; 4],
    /// "Nothing set" (no assignee, no priority, backlog).
    pub neutral: Hsla,
    /// Everything folded together.
    pub other: Hsla,
    /// The one colour of a single-series chart.
    pub primary: Hsla,
}

fn c(hex: u32) -> Hsla {
    rgb(hex).into()
}

impl Theme {
    /// Chart mark colours of this theme.
    pub fn chart(&self) -> ChartColors {
        let (series, ramp, neutral, other) = match self.mode {
            Mode::Light => (
                [
                    0x2a78d6, 0xeb6834, 0x1baf7a, 0xeda100, 0xe87ba4, 0x008300, 0x6250d6, 0xe34948,
                ],
                [0x104281, 0x1c5cab, 0x2a78d6, 0x6da7ec],
                0xa4a7ae,
                0xc9cbd0,
            ),
            Mode::Dark => (
                [
                    0x3987e5, 0xd95926, 0x199e70, 0xc98500, 0xd55181, 0x0ca30c, 0x9085e9, 0xe66767,
                ],
                [0x9ec5f4, 0x6da7ec, 0x3987e5, 0x1c5cab],
                0x6b7079,
                0x45474d,
            ),
        };
        ChartColors {
            series: series.map(c),
            ramp: ramp.map(c),
            neutral: c(neutral),
            other: c(other),
            primary: self.colors.accent,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn luminance(h: Hsla) -> f32 {
        let lin = |c: f32| {
            if c <= 0.03928 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        let r = h.to_rgb();
        0.2126 * lin(r.r) + 0.7152 * lin(r.g) + 0.0722 * lin(r.b)
    }
    fn contrast(a: Hsla, b: Hsla) -> f32 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn every_series_colour_stands_out_from_the_canvas() {
        // Marks need no text contrast (the table repeats every value) but must not vanish.
        for t in [Theme::dark(), Theme::light()] {
            let c = t.chart();
            for (i, s) in c.series.iter().chain(&c.ramp).enumerate() {
                let r = contrast(*s, t.colors.canvas);
                assert!(r >= 2.0, "{:?} mark {i}: {r:.2}", t.mode);
            }
        }
    }

    #[test]
    fn series_colours_are_distinct() {
        for t in [Theme::dark(), Theme::light()] {
            let c = t.chart();
            let all: Vec<_> = c.series.iter().chain([&c.neutral, &c.other]).collect();
            for i in 0..all.len() {
                for j in i + 1..all.len() {
                    assert_ne!(all[i], all[j], "{:?} slots {i} and {j}", t.mode);
                }
            }
        }
    }

    #[test]
    fn the_ramp_fades_towards_the_canvas() {
        for t in [Theme::dark(), Theme::light()] {
            let r = t.chart().ramp.map(|s| contrast(s, t.colors.canvas));
            assert!(r.windows(2).all(|w| w[0] > w[1]), "{:?}: {r:?}", t.mode);
        }
    }
}
