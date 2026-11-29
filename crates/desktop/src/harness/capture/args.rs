//! Command-line parsing for `--capture` / `--record`: `Args` and `parse`.
//!
//! Owns: flag defaults (route `team`, theme `dark`, 1440x900 at scale 2, fixture `default`).
//! Not allowed: touching windows or the app.
#[derive(Clone, Debug)]
pub struct Args {
    pub out: String,
    pub route: String,
    pub theme: String,
    pub size: (f32, f32),
    pub scale: f32,
    pub fixture: String,
    pub state: Option<String>,
    /// `--record <out.mp4> --script <file>`: play a script instead of taking one still.
    pub script: Option<String>,
    /// `--accessibility <file>`: also write what macOS reads from the window.
    pub accessibility: Option<String>,
}

/// Parse `--capture`/`--record` flags (and the script meta line) into `Args`.
pub fn parse() -> Option<Args> {
    let a: Vec<String> = std::env::args().collect();
    let get = |k: &str| {
        a.iter()
            .position(|x| x == k)
            .and_then(|i| a.get(i + 1).cloned())
    };
    let script = get("--script");
    let out = get("--capture").or_else(|| get("--record"))?;
    // A script's `meta` line supplies route/fixture/theme/size/state; explicit flags win.
    let meta = script
        .as_deref()
        .map(crate::record::read_meta)
        .unwrap_or_default();
    let sz = get("--viewport")
        .or_else(|| get("--size"))
        .or(meta.size)
        .unwrap_or_else(|| "1440x900".into());
    let (w, h) = sz.split_once('x').unwrap_or(("1440", "900"));
    Some(Args {
        out,
        route: get("--route")
            .or(meta.route)
            .unwrap_or_else(|| "team".into()),
        theme: get("--theme")
            .or(meta.theme)
            .unwrap_or_else(|| "dark".into()),
        size: (w.parse().unwrap_or(1440.), h.parse().unwrap_or(900.)),
        scale: get("--scale").and_then(|v| v.parse().ok()).unwrap_or(2.0),
        fixture: get("--fixture")
            .or(meta.fixture)
            .unwrap_or_else(|| "default".into()),
        state: get("--state").or(meta.state),
        script,
        accessibility: get("--accessibility"),
    })
}
