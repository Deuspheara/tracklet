//! Layout snapshot tests: render a few routes offscreen with the real binary (`--capture`, default
//! fixture, dark theme, fixed clock) and compare a perceptual hash of the PNG with
//! `tests/snapshots.txt`. The hash is exact (no tolerance): the PNG is reduced to a 64x36 grid of
//! mean luminances and every cell is compared with its right-hand neighbour (a 2,304-bit dHash), so
//! sub-pixel anti-aliasing noise vanishes while moved, resized or recoloured regions flip bits.
//!
//! Update after an intentional UI change:  UPDATE_SNAPSHOTS=1 cargo test -p desktop snapshot
//! Skipped (loudly, not failed) when Metal offscreen rendering is unavailable.
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Command;

const GRID_W: usize = 64;
const GRID_H: usize = 36;
const SIZE: &str = "1440x900";

fn snapshots_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/snapshots.txt")
}

fn load() -> BTreeMap<String, String> {
    std::fs::read_to_string(snapshots_path())
        .unwrap_or_default()
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .filter_map(|l| {
            let (k, v) = l.split_once(' ')?;
            Some((k.to_string(), v.trim().to_string()))
        })
        .collect()
}

fn save(map: &BTreeMap<String, String>) {
    let mut out = String::from(
        "# name hash  (dHash of the offscreen capture, see tests/snapshot.rs; regenerate with UPDATE_SNAPSHOTS=1)\n",
    );
    for (k, v) in map {
        out.push_str(&format!("{k} {v}\n"));
    }
    std::fs::write(snapshots_path(), out).unwrap();
}

/// Mean luminance per grid cell (integer arithmetic, exact), then a left-to-right dHash.
fn dhash(img: &image::RgbaImage) -> String {
    let (w, h) = (img.width() as usize, img.height() as usize);
    let mut sum = vec![0u64; GRID_W * GRID_H];
    let mut cnt = vec![0u64; GRID_W * GRID_H];
    for (x, y, p) in img.enumerate_pixels() {
        let (cx, cy) = (x as usize * GRID_W / w, y as usize * GRID_H / h);
        let l = (p[0] as u64 * 2126 + p[1] as u64 * 7152 + p[2] as u64 * 722) / 1000;
        sum[cy * GRID_W + cx] += l;
        cnt[cy * GRID_W + cx] += 1;
    }
    let mean: Vec<u64> = sum
        .iter()
        .zip(&cnt)
        .map(|(s, c)| s * 16 / (*c).max(1)) // 4 fractional bits keep dark UIs distinguishable
        .collect();
    let mut bits = vec![];
    for y in 0..GRID_H {
        for x in 0..GRID_W {
            // wrap to the next row's first cell at the edge so every cell contributes one bit
            let a = mean[y * GRID_W + x];
            let b = mean[(y * GRID_W + x + 1) % (GRID_W * GRID_H)];
            bits.push(a > b);
        }
    }
    bits.chunks(4)
        .map(|n| {
            let v = n.iter().fold(0u8, |a, b| (a << 1) | *b as u8);
            char::from_digit(v as u32, 16).unwrap()
        })
        .collect()
}

enum Capture {
    Image(image::RgbaImage),
    NoMetal(String),
}

fn capture(route: &str, theme: &str) -> Capture {
    let out = std::env::temp_dir().join(format!(
        "tracklet-snap-{route}-{theme}-{}.png",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&out);
    let res = Command::new(env!("CARGO_BIN_EXE_tracklet"))
        .args(["--capture"])
        .arg(&out)
        .args([
            "--route", route, "--theme", theme, "--size", SIZE, "--scale", "2",
        ])
        .env("TRACKLET_FIXED_NOW_MS", "1750075200000")
        .env("TRACKLET_NO_NOTIFY", "1")
        .env("TRACKLET_PROFILE", "snapshot-test")
        .output()
        .expect("spawn tracklet");
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&res.stdout),
        String::from_utf8_lossy(&res.stderr)
    );
    if !res.status.success() || !out.exists() {
        let l = log.to_lowercase();
        if l.contains("metal")
            || l.contains("no gpu")
            || l.contains("no display")
            || l.contains("window server")
            || l.contains("not implemented for this platform")
        {
            return Capture::NoMetal(log);
        }
        panic!("capture of {route}/{theme} failed ({}):\n{log}", res.status);
    }
    let img = image::open(&out).expect("png").to_rgba8();
    let _ = std::fs::remove_file(&out);
    Capture::Image(img)
}

fn check(route: &str, theme: &str) {
    let name = format!("{route}-{theme}");
    let img = match capture(route, theme) {
        Capture::Image(i) => i,
        Capture::NoMetal(log) => {
            eprintln!("SKIP snapshot {name}: Metal offscreen rendering unavailable:\n{log}");
            return;
        }
    };
    let got = dhash(&img);
    static UPDATE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _g = UPDATE.lock().unwrap_or_else(|e| e.into_inner());
    let mut map = load();
    if std::env::var_os("UPDATE_SNAPSHOTS").is_some() {
        map.insert(name.clone(), got);
        save(&map);
        eprintln!("updated snapshot {name}");
        return;
    }
    let want = map.get(&name).unwrap_or_else(|| {
        panic!("no snapshot for {name}; run UPDATE_SNAPSHOTS=1 cargo test -p desktop snapshot")
    });
    if *want != got {
        let diff: u32 = want
            .chars()
            .zip(got.chars())
            .map(|(a, b)| (a.to_digit(16).unwrap() ^ b.to_digit(16).unwrap()).count_ones())
            .sum();
        panic!(
            "layout of {name} changed: {diff} of {} hash bits differ. If intended: UPDATE_SNAPSHOTS=1 cargo test -p desktop snapshot",
            GRID_W * GRID_H
        );
    }
}

// One test per route; the captures run offscreen and in the background (no window is shown).
#[test]
fn snapshot_team_dark() {
    check("team", "dark");
}
#[test]
fn snapshot_issue_dark() {
    check("issue", "dark");
}
#[test]
fn snapshot_board_dark() {
    check("board", "dark");
}

#[test]
fn dhash_reacts_to_layout_changes_but_not_to_noise() {
    let mut a = image::RgbaImage::from_pixel(1440, 900, image::Rgba([20, 20, 24, 255]));
    for x in 200..700 {
        for y in 100..400 {
            a.put_pixel(x, y, image::Rgba([200, 200, 210, 255]));
        }
    }
    let base = dhash(&a);
    assert_eq!(base, dhash(&a.clone()), "deterministic");
    let mut noisy = a.clone();
    noisy.put_pixel(10, 10, image::Rgba([21, 20, 24, 255]));
    assert_eq!(base, dhash(&noisy), "one-pixel noise is below the grid");
    let mut moved = a.clone();
    for x in 700..760 {
        for y in 100..400 {
            moved.put_pixel(x, y, image::Rgba([200, 200, 210, 255]));
        }
    }
    assert_ne!(base, dhash(&moved), "a widened panel changes the hash");
}
