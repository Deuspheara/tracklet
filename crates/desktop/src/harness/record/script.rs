//! Clip script (`scripts/clips/*.jsonl`) parsing: `Meta` header and timed `Step`s.
//!
//! Owns: `Op`, `Step`, `Meta`, `parse_script`, `read_meta`. Not allowed: touching windows.
use gpui::MouseButton;

#[derive(Debug, Clone)]
pub(super) enum Op {
    Move(String, f64),
    Down(MouseButton),
    Up(MouseButton),
    Key(String),
    Scroll(f32, f32, f64),
    End,
}

#[derive(Debug, Clone)]
pub(super) struct Step {
    pub(super) t: f64,
    pub(super) op: Op,
}

/// Header of a script: `{"meta":{...}}` overrides for route/fixture/theme/size/state.
#[derive(Default, Debug, Clone)]
pub struct Meta {
    pub route: Option<String>,
    pub fixture: Option<String>,
    pub theme: Option<String>,
    pub size: Option<String>,
    pub state: Option<String>,
}

pub(super) fn parse_script(text: &str) -> (Meta, Vec<Step>) {
    let mut meta = Meta::default();
    let mut steps: Vec<Step> = vec![];
    for (n, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with("//") {
            continue;
        }
        let v: serde_json::Value = match serde_json::from_str(line) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("script line {}: {e}", n + 1);
                continue;
            }
        };
        if let Some(m) = v.get("meta") {
            let s = |k: &str| m.get(k).and_then(|x| x.as_str()).map(str::to_string);
            meta = Meta {
                route: s("route"),
                fixture: s("fixture"),
                theme: s("theme"),
                size: s("size"),
                state: s("state"),
            };
            continue;
        }
        let t = v.get("t_ms").and_then(|x| x.as_f64()).unwrap_or(0.);
        let f = |k: &str| v.get(k).and_then(|x| x.as_f64());
        let s = |k: &str| v.get(k).and_then(|x| x.as_str()).map(str::to_string);
        let btn = |v: &serde_json::Value| match v.get("button").and_then(|b| b.as_str()) {
            Some("right") => MouseButton::Right,
            _ => MouseButton::Left,
        };
        match v.get("op").and_then(|x| x.as_str()).unwrap_or("") {
            "move" => {
                let to = s("to").or_else(|| Some(format!("{},{}", f("x")?, f("y")?)));
                if let Some(to) = to {
                    steps.push(Step {
                        t,
                        op: Op::Move(to, f("dur_ms").unwrap_or(0.)),
                    });
                }
            }
            "down" => steps.push(Step {
                t,
                op: Op::Down(btn(&v)),
            }),
            "up" => steps.push(Step {
                t,
                op: Op::Up(btn(&v)),
            }),
            "click" | "rclick" => {
                let b = if v["op"] == "rclick" {
                    MouseButton::Right
                } else {
                    btn(&v)
                };
                if let Some(to) = s("to") {
                    steps.push(Step {
                        t,
                        op: Op::Move(to, 0.),
                    });
                }
                steps.push(Step {
                    t: t + 1.,
                    op: Op::Down(b),
                });
                steps.push(Step {
                    t: t + 70.,
                    op: Op::Up(b),
                });
            }
            "key" => {
                if let Some(k) = s("key") {
                    steps.push(Step { t, op: Op::Key(k) });
                }
            }
            "type" => {
                let dt = f("dt_ms").unwrap_or(45.);
                for (i, c) in s("text").unwrap_or_default().chars().enumerate() {
                    steps.push(Step {
                        t: t + dt * i as f64,
                        op: Op::Key(if c == ' ' {
                            "space".into()
                        } else {
                            c.to_string()
                        }),
                    });
                }
            }
            "scroll" => steps.push(Step {
                t,
                op: Op::Scroll(
                    f("dx").unwrap_or(0.) as f32,
                    f("dy").unwrap_or(0.) as f32,
                    f("dur_ms").unwrap_or(0.),
                ),
            }),
            "wait" => steps.push(Step { t, op: Op::End }),
            o => eprintln!("script line {}: unknown op {o:?}", n + 1),
        }
    }
    steps.sort_by(|a, b| a.t.partial_cmp(&b.t).unwrap());
    (meta, steps)
}

/// Script meta (route/theme/...) for `capture::parse`, read before the window exists.
pub fn read_meta(path: &str) -> Meta {
    std::fs::read_to_string(path)
        .map(|t| parse_script(&t).0)
        .unwrap_or_default()
}
