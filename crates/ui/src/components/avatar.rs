//! Companion avatar (TRK-270): a small drawn character on a tinted tile, round for people,
//! rounded square for agents; and the project tile (white Phosphor symbol on a gradient tile).
//! Props: `avatar(name, is_agent, size)`; `companion(character, face, hue, agent, size)`;
//! `project_tile(icon, hue, size)`.
//! States: rest only (static).
//! Entry points: `avatar`, `companion`, `project_tile`, `set_looks`, `Look`.
//! Owns: the process-wide `name -> Look` table that `avatar` reads, so the ~50 call sites that
//! only know a name show what the person chose; the app refreshes it when people change.
//! Not allowed: IO, reading entities (the app resolves rows and defaults, see `data::avatars`).
use crate::theme::*;
use gpui::prelude::*;
use gpui::{Div, Hsla, SharedString, div, linear_color_stop, linear_gradient, px, svg};
use model::{CHARACTERS, FACES, PROJECT_ICONS as PROJECT_SYMBOLS};
use std::collections::HashMap;
use std::sync::{Arc, RwLock};

/// What a person looks like: character, face and the hue of their colour (0..1).
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub character: String,
    pub face: String,
    pub hue: f32,
}

static LOOKS: RwLock<Option<Arc<HashMap<String, Look>>>> = RwLock::new(None);

/// Replaces the table `avatar` reads (called by the app when people or avatars change).
pub fn set_looks(looks: HashMap<String, Look>) {
    if let Ok(mut g) = LOOKS.write() {
        *g = Some(Arc::new(looks));
    }
}

fn look_of(name: &str, is_agent: bool) -> Look {
    if let Some(l) = LOOKS
        .read()
        .ok()
        .and_then(|g| g.as_ref().and_then(|m| m.get(name).cloned()))
    {
        return l;
    }
    // Not a known person (a deleted account, a test): a stable pick from the name.
    let h = name
        .bytes()
        .fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32)) as usize;
    Look {
        character: if is_agent {
            "robot".into()
        } else {
            CHARACTERS[h % CHARACTERS.len()].into()
        },
        face: FACES[(h / CHARACTERS.len()) % FACES.len()].into(),
        hue: avatar_color(name).h,
    }
}

fn layer(path: String, size: f32, color: Hsla) -> Div {
    div().absolute().inset_0().child(
        svg()
            .path(SharedString::from(path))
            .size(px(size))
            .text_color(color),
    )
}

const WHITE: Hsla = Hsla {
    h: 0.,
    s: 0.,
    l: 1.,
    a: 1.,
};

/// A person's companion: `hue` is the hue of their colour; people are round, agents are
/// rounded squares.
pub fn companion(character: &str, face: &str, hue: f32, agent: bool, size: f32) -> Div {
    let hsl = |s: f32, l: f32| Hsla {
        h: hue,
        s,
        l,
        a: 1.0,
    };
    let ink = Hsla {
        h: 252. / 360.,
        s: 0.15,
        l: 0.13,
        a: 1.0,
    };
    // A character or face this build does not know (a newer build wrote it) shows the first of
    // the list rather than nothing.
    let character = CHARACTERS
        .iter()
        .find(|c| **c == character)
        .unwrap_or(&CHARACTERS[0]);
    let face = FACES.iter().find(|f| **f == face).unwrap_or(&FACES[0]);
    let white = |size| layer(format!("icons/avatar-face-{face}-white.svg"), size, WHITE);
    let mut el = div()
        .relative()
        .size(px(size))
        .flex_none()
        .overflow_hidden()
        .bg(hsl(0.80, 0.88))
        .child(layer(
            format!("icons/avatar-body-{character}.svg"),
            size,
            hsl(0.72, 0.62),
        ));
    // The owl's whites sit under its pupils, the visor's eyes on top of its band.
    if *face == "owl" {
        el = el.child(white(size));
    }
    el = el.child(layer(format!("icons/avatar-face-{face}.svg"), size, ink));
    if *face == "visor" {
        el = el.child(white(size));
    }
    if agent {
        el.rounded(px(size * 0.28))
    } else {
        el.rounded_full()
    }
}

/// The companion of the person called `name` (their choice, else a stable default), round for
/// people and a rounded square for agents.
pub fn avatar(name: &str, is_agent: bool, size: f32) -> impl IntoElement {
    let l = look_of(name, is_agent);
    companion(&l.character, &l.face, l.hue, is_agent, size)
}

/// A project's symbol: white Phosphor glyph on a gradient tile of the project colour's hue.
pub fn project_tile(icon: &str, hue: f32, size: f32) -> Div {
    let icon = PROJECT_SYMBOLS
        .iter()
        .find(|i| **i == icon)
        .unwrap_or(&PROJECT_SYMBOLS[0]);
    let from = Hsla {
        h: hue,
        s: 0.78,
        l: 0.63,
        a: 1.0,
    };
    let to = Hsla {
        h: (hue + 18. / 360.).fract(),
        s: 0.70,
        l: 0.48,
        a: 1.0,
    };
    div()
        .size(px(size))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(size * 0.3))
        .bg(linear_gradient(
            145.,
            linear_color_stop(from, 0.),
            linear_color_stop(to, 1.),
        ))
        .child(
            svg()
                .path(SharedString::from(format!("icons/ph-{icon}.svg")))
                .size(px(size * 0.66))
                .text_color(WHITE),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::AssetSource;

    #[test]
    fn unknown_names_get_a_stable_look() {
        let a = look_of("Ada Moreau", false);
        assert_eq!(a, look_of("Ada Moreau", false));
        assert!(CHARACTERS.contains(&a.character.as_str()));
        assert!(FACES.contains(&a.face.as_str()));
        assert_eq!(look_of("Triage Bot", true).character, "robot");
    }

    #[test]
    fn every_drawing_is_embedded() {
        let assets = crate::assets::Assets;
        let has = |p: String| assets.load(&p).unwrap().is_some();
        for c in CHARACTERS {
            assert!(has(format!("icons/avatar-body-{c}.svg")), "{c}");
        }
        for f in FACES {
            assert!(has(format!("icons/avatar-face-{f}.svg")), "{f}");
        }
        for f in ["owl", "visor"] {
            assert!(has(format!("icons/avatar-face-{f}-white.svg")), "{f}");
        }
        for i in PROJECT_SYMBOLS {
            assert!(has(format!("icons/ph-{i}.svg")), "{i}");
        }
    }
}
