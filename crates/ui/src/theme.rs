//! Design tokens. Tracklet's identity: a quiet graphite surface with a single teal accent,
//! dense rows, 1px hairlines, and small type. Everything visual reads from here.
use gpui::{App, Global, Hsla, Pixels, px, rgb};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Dark,
    Light,
}

/// Semantic colour roles. Legacy names (`bg`, `surface`,
/// `raised`, `hover`, `selected`, `border`, `muted`, `faint`) are kept as aliases of the new roles.
#[derive(Clone, Copy, Debug)]
pub struct Colors {
    // surfaces
    pub window: Hsla,
    pub canvas: Hsla,
    pub raised: Hsla,
    /// The floating cards of the side rails, and a row of theirs under the pointer.
    pub card: Hsla,
    pub card_hover: Hsla,
    /// The fill of a round button or tab under the pointer.
    pub control_hover: Hsla,
    pub group_header: Hsla,
    pub popover: Hsla,
    pub popover_hover: Hsla,
    /// A control drawn on a popover (a select, a chip, a segment), and the chosen one.
    pub popover_field: Hsla,
    pub popover_field_on: Hsla,
    pub row_hover: Hsla,
    pub row_selected: Hsla,
    pub sidebar_active: Hsla,
    pub control: Hsla,
    pub control_active: Hsla,
    pub input: Hsla,
    pub overlay: Hsla,
    // borders
    pub border_panel: Hsla,
    pub border_subtle: Hsla,
    pub border_strong: Hsla,
    pub border_focus: Hsla,
    // text
    pub text: Hsla,
    pub text_secondary: Hsla,
    pub text_tertiary: Hsla,
    pub text_quaternary: Hsla,
    /// Row ids, dates, chip text, section labels (measured brighter than tertiary in the ref).
    pub text_meta: Hsla,
    /// Highest-contrast ink (search result titles, strong titles): pure black in light, white in dark.
    pub text_strong: Hsla,
    pub text_link: Hsla,
    /// Navigation chrome at rest (sidebar rows and icons, section labels): it recedes behind the
    /// page, and the row that is showing takes `text`.
    pub nav_text: Hsla,
    // accent + semantic
    pub accent: Hsla,
    pub accent_hover: Hsla,
    pub accent_fg: Hsla,
    pub accent_soft: Hsla,
    pub danger: Hsla,
    pub warn: Hsla,
    pub ok: Hsla,
    pub info: Hsla,
    pub urgent: Hsla,
    // workflow status glyph colours by state kind
    pub status_backlog: Hsla,
    pub status_todo: Hsla,
    pub status_progress: Hsla,
    pub status_done: Hsla,
    pub status_canceled: Hsla,
    // legacy aliases
    pub bg: Hsla,
    pub surface: Hsla,
    pub hover: Hsla,
    pub selected: Hsla,
    pub border: Hsla,
    pub muted: Hsla,
    pub faint: Hsla,
}

#[derive(Clone, Copy, Debug)]
pub struct Spacing {
    pub xs: Pixels,
    pub sm: Pixels,
    pub md: Pixels,
    pub lg: Pixels,
    pub xl: Pixels,
    pub xxl: Pixels,
}

#[derive(Clone, Copy, Debug)]
pub struct Radii {
    pub sm: Pixels,
    pub md: Pixels,
    pub lg: Pixels,
    pub xl: Pixels,
    /// More than half of any control's height: fully round ends.
    pub pill: Pixels,
}

#[derive(Clone, Copy, Debug)]
pub struct TypeScale {
    pub kbd: Pixels,
    pub micro: Pixels,
    pub small: Pixels,
    pub body: Pixels,
    pub title: Pixels,
    pub heading: Pixels,
}

#[derive(Clone, Copy, Debug)]
pub struct Theme {
    pub mode: Mode,
    pub colors: Colors,
    pub spacing: Spacing,
    pub radii: Radii,
    pub text: TypeScale,
    pub row_height: Pixels,
}

impl Global for Theme {}

fn c(hex: u32) -> Hsla {
    rgb(hex).into()
}
fn ca(hex: u32, a: f32) -> Hsla {
    let mut h = c(hex);
    h.a = a;
    h
}

impl Theme {
    /// Dark palette (default).
    pub fn dark() -> Theme {
        let canvas = c(0x121213);
        let text_tertiary = c(0x9c9da0);
        let text_quaternary = c(0x6e6f73);
        let (row_hover, row_selected, border_subtle) =
            (ca(0xffffff, 0.06), c(0x24263a), c(0x1b1c1e));
        let accent = c(0x6065db);
        Theme {
            mode: Mode::Dark,
            colors: Colors {
                window: c(0x09090a),
                canvas,
                raised: c(0x18191a),
                card: c(0x171819),
                card_hover: c(0x232426),
                control_hover: c(0x28292b),
                group_header: c(0x19191b),
                popover: c(0x212122),
                popover_hover: c(0x2e2f31),
                popover_field: c(0x2a2b2c),
                popover_field_on: c(0x38393b),
                row_hover,
                row_selected,
                sidebar_active: c(0x222325),
                control: c(0x1d1e20),
                control_active: c(0x2d2e30),
                input: c(0x171819),
                overlay: ca(0x000000, 0.5),
                border_panel: c(0x252628),
                border_subtle,
                border_strong: c(0x333336),
                border_focus: accent,
                text: c(0xf7f8f8),
                text_secondary: c(0xe3e4e6),
                text_tertiary,
                text_quaternary,
                text_meta: c(0xb0b1b4),
                text_strong: c(0xffffff),
                text_link: c(0x8c93e8),
                nav_text: c(0x939497),
                accent,
                accent_hover: c(0x6f7be0),
                accent_fg: c(0xffffff),
                accent_soft: ca(0x5e6ad2, 0.14),
                danger: c(0xeb5757),
                warn: c(0xf2994a),
                ok: c(0x4cb782),
                info: c(0x4ea7fc),
                urgent: c(0xfc7840),
                status_backlog: c(0x8a8f98),
                status_todo: c(0xe2e2e2),
                status_progress: c(0xf2c94c),
                status_done: accent,
                status_canceled: c(0x95a2b3),
                bg: canvas,
                surface: c(0x09090a),
                hover: row_hover,
                selected: row_selected,
                border: border_subtle,
                muted: text_tertiary,
                faint: text_quaternary,
            },
            spacing: SPACING,
            radii: RADII,
            text: TYPE,
            row_height: px(metrics::ROW_H),
        }
    }

    /// Light palette.
    pub fn light() -> Theme {
        let canvas = c(0xf9f9fa);
        let text_tertiary = c(0x5c5c60);
        let text_quaternary = c(0x8b8b90);
        let (row_hover, row_selected, border_subtle) =
            (ca(0x000000, 0.045), c(0xe8eafa), c(0xe8e8ea));
        let accent = c(0x5e6ad2);
        Theme {
            mode: Mode::Light,
            colors: Colors {
                window: c(0xefeff0),
                canvas,
                raised: c(0xffffff),
                card: c(0xffffff),
                card_hover: c(0xf1f1f3),
                control_hover: c(0xf3f3f5),
                group_header: c(0xf0f0f2),
                popover: c(0xffffff),
                popover_hover: c(0xefeff1),
                popover_field: c(0xf2f2f4),
                popover_field_on: c(0xe4e4e8),
                row_hover,
                row_selected,
                sidebar_active: c(0xe2e2e4),
                control: c(0xffffff),
                control_active: c(0xe9e9eb),
                input: c(0xffffff),
                overlay: ca(0x000000, 0.27),
                border_panel: c(0xe0e0e2),
                border_subtle,
                border_strong: c(0xd4d4d7),
                border_focus: accent,
                text: c(0x1b1b1d),
                text_secondary: c(0x303033),
                text_tertiary,
                text_quaternary,
                text_meta: c(0x5f5f64),
                text_strong: c(0x000000),
                text_link: c(0x5e6ad2),
                nav_text: c(0x58585d),
                accent,
                accent_hover: c(0x4f5bc0),
                accent_fg: c(0xffffff),
                accent_soft: ca(0x5e6ad2, 0.12),
                danger: c(0xeb5757),
                warn: c(0xf2994a),
                ok: c(0x4cb782),
                info: c(0x4ea7fc),
                urgent: c(0xfc7840),
                status_backlog: c(0x95a2b3),
                status_todo: c(0xb0b3ba),
                status_progress: c(0xf2c94c),
                status_done: accent,
                status_canceled: c(0x95a2b3),
                bg: canvas,
                surface: c(0xf5f5f5),
                hover: row_hover,
                selected: row_selected,
                border: border_subtle,
                muted: text_tertiary,
                faint: text_quaternary,
            },
            spacing: SPACING,
            radii: RADII,
            text: TYPE,
            row_height: px(metrics::ROW_H),
        }
    }

    /// Glyph colour for a workflow state kind (0 backlog .. 4 canceled).
    pub fn status_color(&self, kind: i64) -> Hsla {
        match kind {
            0 => self.colors.status_backlog,
            1 => self.colors.status_todo,
            2 => self.colors.status_progress,
            3 => self.colors.status_done,
            _ => self.colors.status_canceled,
        }
    }

    /// The other mode's theme.
    pub fn toggled(&self) -> Theme {
        if self.mode == Mode::Dark {
            Theme::light()
        } else {
            Theme::dark()
        }
    }
}

const SPACING: Spacing = Spacing {
    xs: px(2.),
    sm: px(4.),
    md: px(8.),
    lg: px(12.),
    xl: px(16.),
    xxl: px(24.),
};
const RADII: Radii = Radii {
    sm: px(8.),
    md: px(10.),
    lg: px(14.),
    xl: px(18.),
    pill: px(999.),
};
const TYPE: TypeScale = TypeScale {
    kbd: px(11.),
    micro: px(11.),
    small: px(12.),
    body: px(13.),
    title: px(15.),
    heading: px(22.),
};

/// Layout metrics from DESIGN.md §3.1 (logical px).
pub mod metrics {
    /// Sidebar width (px).
    pub const SIDEBAR_W: f32 = 244.;
    /// Height of the strip across the top of the window, which stands where the system title bar
    /// stood.
    pub const TITLE_BAR_H: f32 = 43.;
    /// Where the macOS window buttons sit in that strip: the left and top of the first one.
    pub const LIGHTS_X: f32 = 14.;
    pub const LIGHTS_Y: f32 = 14.;
    /// Width the strip leaves free for the window buttons.
    pub const LIGHTS_W: f32 = 80.;
    /// Height of the two bars at the top of a page: the location bar and the view bar.
    pub const BAR_H: f32 = 44.;
    /// Left and right inset of those bars.
    pub const BAR_PAD: f32 = 8.;
    /// Space between a list row's highlight and the edges of the page.
    pub const ROW_INSET: f32 = 8.;
    /// Glyph size of sidebar rows.
    pub const NAV_ICON: f32 = 14.;
    /// Inset of the main panel (px).
    pub const INSET: f32 = 8.;
    /// Page header height (px).
    pub const HEADER_H: f32 = 40.;
    /// Filter bar height (px).
    pub const FILTERBAR_H: f32 = 40.;
    /// Group header row height (px).
    pub const GROUP_H: f32 = 36.6;
    /// Issue row height (px).
    pub const ROW_H: f32 = 44.;
    /// Sub-issue row height (px).
    pub const SUB_ROW_H: f32 = 36.;
    /// Sidebar item height (px).
    pub const SIDEBAR_ITEM_H: f32 = 28.;
    /// Vertical pitch of sidebar rows (28 high + 1.3 gap), measured from the ref.
    pub const SIDEBAR_PITCH: f32 = 29.3;
    /// Where an issue row's first glyph starts, and a group heading's under it: the checkbox and
    /// the heading's caret stand centred between the highlight's edge and that glyph.
    pub const ROW_PAD_L: f32 = 44.;
    /// Row right padding (px).
    pub const ROW_PAD_R: f32 = 24.;
    /// Picker row height (px).
    pub const PICKER_ROW_H: f32 = 32.;
    /// Picker width (px).
    pub const PICKER_W: f32 = 208.;
    /// Create modal width (px).
    pub const MODAL_W: f32 = 750.;
    /// Command palette width (px).
    pub const PALETTE_W: f32 = 720.;
    /// Properties rail width (px).
    pub const PROPS_W: f32 = 244.;
    /// Detail content max width (px).
    pub const CONTENT_MAX: f32 = 760.;
    /// Inbox list column width (px).
    pub const INBOX_COL_W: f32 = 400.;
    /// Board column width (px).
    pub const BOARD_COL: f32 = 348.;
    /// Standard control height (px).
    pub const CONTROL_H: f32 = 28.;
    /// Width of the keyboard focus ring (px).
    pub const FOCUS_RING_W: f32 = 1.;
    /// Clear space between a control and its focus ring (px).
    pub const FOCUS_RING_OFFSET: f32 = 2.;
}

/// Active theme from the app global.
pub fn theme(cx: &App) -> Theme {
    *cx.global::<Theme>()
}

/// Label colour of a user avatar (stable per id string).
pub fn avatar_color(seed: &str) -> Hsla {
    let h = seed
        .bytes()
        .fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
    Hsla {
        h: (h % 360) as f32 / 360.0,
        s: 0.45,
        l: 0.46,
        a: 1.0,
    }
}

/// Initials ink on avatar discs (white in both modes).
pub const AVATAR_INK: Hsla = Hsla {
    h: 0.0,
    s: 0.0,
    l: 1.0,
    a: 1.0,
};

/// Parse `#rrggbb` into a colour (token definitions only).
pub fn parse_hex(s: &str) -> Hsla {
    let t = s.trim_start_matches('#');
    u32::from_str_radix(t, 16)
        .map(c)
        .unwrap_or_else(|_| c(0x8d969a))
}

/// Font family bundled with the app.
pub const FONT_UI: &str = "Inter";
/// Inter's display cut (semibold only), for large titles.
pub const FONT_DISPLAY: &str = "Inter Display";

/// Monospace family for issue keys (bundled IBM Plex Mono).
pub const FONT_MONO: &str = "IBM Plex Mono";

/// Digits of one width, so that issue keys of a list line up.
pub fn tabular_digits() -> gpui::FontFeatures {
    gpui::FontFeatures(std::sync::Arc::new(vec![("tnum".into(), 1)]))
}

/// Hex colour given to a label created without an explicit colour (stored in the synced row).
pub const DEFAULT_LABEL_HEX: &str = "#8d969a";

#[cfg(test)]
mod tests {
    use super::*;

    fn lin(c: f32) -> f32 {
        if c <= 0.03928 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    }
    fn luminance(h: Hsla) -> f32 {
        let r = h.to_rgb();
        0.2126 * lin(r.r) + 0.7152 * lin(r.g) + 0.0722 * lin(r.b)
    }
    /// WCAG contrast ratio, with the foreground alpha-composited over the background.
    fn contrast(fg: Hsla, bg: Hsla) -> f32 {
        let (f, b) = (fg.to_rgb(), bg.to_rgb());
        let mix = |x: f32, y: f32| x * f.a + y * (1.0 - f.a);
        let blended = gpui::Rgba {
            r: mix(f.r, b.r),
            g: mix(f.g, b.g),
            b: mix(f.b, b.b),
            a: 1.0,
        };
        let (l1, l2) = (luminance(blended.into()), luminance(bg));
        let (hi, lo) = if l1 > l2 { (l1, l2) } else { (l2, l1) };
        (hi + 0.05) / (lo + 0.05)
    }

    /// `top` as it shows over `under`.
    fn over(top: Hsla, under: Hsla) -> Hsla {
        let (f, b) = (top.to_rgb(), under.to_rgb());
        let mix = |x: f32, y: f32| x * f.a + y * (1.0 - f.a);
        gpui::Rgba {
            r: mix(f.r, b.r),
            g: mix(f.g, b.g),
            b: mix(f.b, b.b),
            a: 1.0,
        }
        .into()
    }

    #[test]
    fn hover_shows_on_every_surface_it_lies_on() {
        for (name, t) in [("dark", Theme::dark()), ("light", Theme::light())] {
            let c = &t.colors;
            for (tok, bg) in [
                ("window", c.window),
                ("canvas", c.canvas),
                ("group_header", c.group_header),
                ("card", c.card),
                ("popover", c.popover),
            ] {
                let r = contrast(over(c.row_hover, bg), bg);
                assert!(r >= 1.08, "{name} hover on {tok}: {r:.3}");
            }
            let r = contrast(c.control_hover, c.control);
            assert!(r >= 1.08, "{name} control hover: {r:.3}");
        }
    }

    #[test]
    fn primary_and_secondary_text_meet_aa_on_canvas() {
        for (name, t) in [("dark", Theme::dark()), ("light", Theme::light())] {
            let c = &t.colors;
            for (tok, fg) in [("text", c.text), ("text_secondary", c.text_secondary)] {
                let r = contrast(fg, c.canvas);
                assert!(r >= 4.5, "{name} {tok} on canvas: {r:.2} < 4.5");
            }
        }
    }

    #[test]
    fn navigation_text_recedes_but_stays_readable() {
        for (name, t) in [("dark", Theme::dark()), ("light", Theme::light())] {
            let c = &t.colors;
            let at_rest = contrast(c.nav_text, c.window);
            assert!(
                at_rest >= 4.5,
                "{name} nav_text on window: {at_rest:.2} < 4.5"
            );
            assert!(
                contrast(c.text, c.window) > at_rest,
                "{name}: the row showing stands out"
            );
            for (tok, bg) in [
                ("row_hover", c.row_hover),
                ("sidebar_active", c.sidebar_active),
            ] {
                let r = contrast(c.nav_text, over(bg, c.window));
                assert!(r >= 4.5, "{name} nav_text on {tok}: {r:.2} < 4.5");
            }
        }
    }

    #[test]
    fn primary_text_is_also_readable_on_every_surface() {
        for (name, t) in [("dark", Theme::dark()), ("light", Theme::light())] {
            let c = &t.colors;
            for (tok, bg) in [
                ("raised", c.raised),
                ("popover", c.popover),
                ("row_hover", c.row_hover),
                ("row_selected", c.row_selected),
                ("control", c.control),
                ("card", c.card),
                ("card_hover", c.card_hover),
            ] {
                let r = contrast(c.text, over(bg, c.canvas));
                assert!(r >= 4.5, "{name} text on {tok}: {r:.2} < 4.5");
            }
        }
    }

    #[test]
    fn text_ramp_is_monotonic_against_canvas() {
        // primary stands out more than secondary, which stands out more than tertiary
        for t in [Theme::dark(), Theme::light()] {
            let c = &t.colors;
            let r = |fg| contrast(fg, c.canvas);
            assert!(r(c.text) > r(c.text_secondary));
            assert!(r(c.text_secondary) > r(c.text_tertiary));
            assert!(r(c.text_tertiary) >= r(c.text_quaternary));
        }
    }

    #[test]
    fn accent_label_is_readable_on_accent() {
        for t in [Theme::dark(), Theme::light()] {
            let r = contrast(t.colors.accent_fg, t.colors.accent);
            assert!(r >= 3.0, "accent_fg on accent: {r:.2}");
        }
    }

    #[test]
    fn toggled_flips_between_the_two_palettes() {
        let (d, l) = (Theme::dark(), Theme::light());
        assert_eq!(d.toggled().colors.canvas, l.colors.canvas);
        assert_eq!(l.toggled().colors.canvas, d.colors.canvas);
        assert!(luminance(d.colors.canvas) < 0.1 && luminance(l.colors.canvas) > 0.5);
    }

    #[test]
    fn status_colors_are_distinct_per_kind() {
        let t = Theme::dark();
        let all: Vec<_> = (0..5).map(|k| t.status_color(k)).collect();
        for i in 0..all.len() {
            for j in i + 1..all.len() {
                assert_ne!(all[i], all[j], "kinds {i} and {j} share a colour");
            }
        }
    }

    #[test]
    fn hex_parsing_and_avatar_colors() {
        let red = parse_hex("#ff0000").to_rgb();
        assert!((red.r - 1.0).abs() < 1e-3 && red.g < 1e-3 && red.b < 1e-3);
        assert_eq!(parse_hex("ff0000"), parse_hex("#ff0000"));
        assert_eq!(
            parse_hex("nonsense"),
            parse_hex("#8d969a"),
            "falls back to grey"
        );
        assert_eq!(avatar_color("ada"), avatar_color("ada"));
        assert_ne!(avatar_color("ada"), avatar_color("bob"));
    }
}
