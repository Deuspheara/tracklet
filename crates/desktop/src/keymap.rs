//! Key bindings live in a JSON file the user can override:
//! `~/.config/tracklet/keymap.json` (same format as `keymap.default.json`, later entries win).
//! Every binding targets a GPUI action by name, e.g. `"c": "tracklet::CreateIssue"`.
//! `shortcut_for(action)` derives the keycap text of tooltips from the same JSON (default plus user
//! override), so hints never drift from the real bindings.
use gpui::{App, KeyBinding, KeyBindingContextPredicate};
use std::rc::Rc;

const DEFAULT: &str = include_str!("../keymap.default.json");

/// Path of the user keymap override file.
pub fn user_keymap_path() -> Option<std::path::PathBuf> {
    crate::services::paths::config_root().map(|d| d.join("keymap.json"))
}

fn load(cx: &mut App, src: &str, origin: &str) {
    let Ok(entries) = serde_json::from_str::<Vec<serde_json::Value>>(src) else {
        eprintln!("keymap ({origin}): invalid JSON, ignored");
        return;
    };
    let mut bindings = vec![];
    for e in entries {
        let ctx = e["context"]
            .as_str()
            .and_then(|c| KeyBindingContextPredicate::parse(c).ok())
            .map(Rc::new);
        let Some(map) = e["bindings"].as_object() else {
            continue;
        };
        for (keys, action) in map {
            let Some(name) = action.as_str() else {
                continue;
            };
            match cx.build_action(name, None) {
                Ok(a) => match KeyBinding::load(keys, a, ctx.clone(), false, None, cx) {
                    Ok(b) => bindings.push(b),
                    Err(e) => eprintln!("keymap ({origin}): bad keystroke `{keys}`: {e}"),
                },
                Err(e) => eprintln!("keymap ({origin}): unknown action `{name}`: {e}"),
            }
        }
    }
    cx.bind_keys(bindings);
}

/// The browser's find cannot see into the canvas: ⌘F / Ctrl-F opens the app's search instead.
const BROWSER: &str = r#"[{"context": "Tracklet", "bindings":
    {"cmd-f": "tracklet::OpenSearch", "ctrl-f": "tracklet::OpenSearch"}}]"#;

/// Install the default (and user) key bindings.
pub fn install(cx: &mut App) {
    load(cx, DEFAULT, "default");
    if crate::platform::WEB {
        load(cx, BROWSER, "browser");
    }
    if let Some(p) = user_keymap_path()
        && let Ok(src) = crate::platform::fs::read_to_string(&p)
    {
        load(cx, &src, &p.display().to_string());
    }
}

/// Keycap text for the first binding of `action` (e.g. `"tracklet::PickStatus"` -> `"S"`,
/// `"tracklet::GoBack"` -> `"⌘["`), read from the default keymap and the user override.
/// Bindings with `cmd` win over `ctrl` twins. `None` when the action is unbound.
pub fn shortcut_for(action: &str) -> Option<&'static str> {
    static MAP: std::sync::OnceLock<std::collections::HashMap<String, &'static str>> =
        std::sync::OnceLock::new();
    MAP.get_or_init(|| {
        let mut srcs = vec![DEFAULT.to_string()];
        if let Some(p) = user_keymap_path()
            && let Ok(src) = crate::platform::fs::read_to_string(p)
        {
            srcs.push(src);
        }
        let srcs: Vec<&str> = srcs.iter().map(String::as_str).collect();
        shortcut_map(&srcs)
            .into_iter()
            .map(|(k, v)| (k, &*Box::leak(v.into_boxed_str())))
            .collect()
    })
    .get(action)
    .copied()
}

/// Like `shortcut_for`, but only bindings whose keymap context starts with `context`
/// (`"IssueDetail"`: `issue::PickEstimate` is `E` there but `⇧E` in lists).
pub fn shortcut_in(context: &str, action: &str) -> Option<&'static str> {
    shortcut_for(&format!("{context}@{action}")).or_else(|| shortcut_for(action))
}

/// Action name -> keycap text over keymap JSON sources (later sources override earlier ones).
/// Also holds `"<first context word>@<action>"` entries for `shortcut_in`.
fn shortcut_map(srcs: &[&str]) -> std::collections::HashMap<String, String> {
    // name -> (uses cmd, keycap text)
    let mut out: std::collections::HashMap<String, (bool, String)> = Default::default();
    for src in srcs {
        let Ok(entries) = serde_json::from_str::<Vec<serde_json::Value>>(src) else {
            continue;
        };
        let mut seen_here: std::collections::HashSet<String> = Default::default();
        for e in entries {
            let Some(map) = e["bindings"].as_object() else {
                continue;
            };
            let ctx = e["context"]
                .as_str()
                .and_then(|c| c.split_whitespace().next())
                .unwrap_or("");
            for (keys, action) in map {
                let Some(action) = action.as_str() else {
                    continue;
                };
                let has_cmd = keys.split(' ').any(|k| k.split('-').any(|m| m == "cmd"));
                for name in [action.to_string(), format!("{ctx}@{action}")] {
                    let fresh = seen_here.insert(name.clone());
                    match out.get(&name) {
                        // Same source: keep the first binding unless this one uses cmd and it did not.
                        Some((c, _)) if !fresh && (*c || !has_cmd) => {}
                        _ => {
                            out.insert(name, (has_cmd, keycap_text(keys)));
                        }
                    }
                }
            }
        }
    }
    out.into_iter().map(|(k, (_, v))| (k, v)).collect()
}

/// `"cmd-shift-c"` -> `"⇧⌘C"`, `"g i"` -> `"G I"`, `"escape"` -> `"Esc"`.
fn keycap_text(keys: &str) -> String {
    keys.split(' ')
        .map(|stroke| {
            let parts: Vec<&str> = stroke.split('-').collect();
            // A trailing `-` key splits into an empty last part; keep it simple (no such binding).
            let (mods, key) = parts.split_at(parts.len() - 1);
            let mut s = String::new();
            for (m, g) in [("ctrl", "⌃"), ("alt", "⌥"), ("shift", "⇧"), ("cmd", "⌘")] {
                if mods.contains(&m) {
                    s.push_str(g);
                }
            }
            s.push_str(match key[0] {
                "enter" => "↵",
                "escape" => "Esc",
                "backspace" => "⌫",
                "pageup" => "PgUp",
                "pagedown" => "PgDn",
                "space" => "Space",
                "up" => "↑",
                "down" => "↓",
                "left" => "←",
                "right" => "→",
                k => return format!("{s}{}", k.to_uppercase()),
            });
            s
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keycaps_use_mac_glyphs() {
        assert_eq!(keycap_text("cmd-shift-c"), "⇧⌘C");
        assert_eq!(keycap_text("g i"), "G I");
        assert_eq!(keycap_text("escape"), "Esc");
        assert_eq!(keycap_text("cmd-backspace"), "⌘⌫");
    }

    #[test]
    fn default_keymap_gives_real_hints() {
        let m = shortcut_map(&[DEFAULT]);
        assert_eq!(m["tracklet::PickStatus"], "S");
        assert_eq!(m["tracklet::GoBack"], "⌘[");
        assert_eq!(m["tracklet::OpenPalette"], "⌘K");
        assert_eq!(m["issue::DatePrevMonth"], "PgUp");
        assert_eq!(m["issue::OpenIssueMenu"], "⌘.");
        assert_eq!(m["IssueDetail@issue::PickEstimate"], "E");
        assert_eq!(m["IssueList@issue::PickEstimate"], "⇧E");
    }

    #[test]
    fn later_sources_override() {
        let user = r#"[{"bindings":{"w":"tracklet::PickStatus"}}]"#;
        assert_eq!(shortcut_map(&[DEFAULT, user])["tracklet::PickStatus"], "W");
    }
}
