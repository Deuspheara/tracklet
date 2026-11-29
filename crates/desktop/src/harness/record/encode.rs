//! Clip output: ffmpeg `Encoder`, logical-pixel downsampling, per-clip bench JSON.
//!
//! Owns: `Encoder`, `to_logical`, `write_bench`. Not allowed: input injection.
use super::{BUDGET_MS, FPS};
use image::RgbaImage;
use std::io::Write as _;

pub(super) struct Encoder {
    child: std::process::Child,
    tx: Option<std::sync::mpsc::SyncSender<std::sync::Arc<Vec<u8>>>>,
    th: Option<std::thread::JoinHandle<()>>,
}

impl Encoder {
    pub(super) fn start(out: &str, w: u32, h: u32) -> Option<Encoder> {
        if let Some(d) = std::path::Path::new(out).parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let mut child = std::process::Command::new("ffmpeg")
            .args([
                "-y",
                "-loglevel",
                "error",
                "-f",
                "rawvideo",
                "-pix_fmt",
                "rgba",
            ])
            .args([
                "-s",
                &format!("{w}x{h}"),
                "-framerate",
                &FPS.to_string(),
                "-i",
                "-",
            ])
            .args([
                "-c:v", "libx264", "-preset", "veryfast", "-pix_fmt", "yuv420p",
            ])
            .args(["-crf", "17", "-movflags", "+faststart", out])
            .stdin(std::process::Stdio::piped())
            .spawn()
            .map_err(|e| eprintln!("ffmpeg: {e} (brew install ffmpeg)"))
            .ok()?;
        let mut stdin = child.stdin.take()?;
        let (tx, rx) = std::sync::mpsc::sync_channel::<std::sync::Arc<Vec<u8>>>(48);
        let th = std::thread::spawn(move || {
            while let Ok(f) = rx.recv() {
                if stdin.write_all(&f).is_err() {
                    break;
                }
            }
        });
        Some(Encoder {
            child,
            tx: Some(tx),
            th: Some(th),
        })
    }

    pub(super) fn push(&self, frame: &std::sync::Arc<Vec<u8>>, repeat: usize) {
        for _ in 0..repeat {
            if let Some(tx) = &self.tx {
                let _ = tx.send(frame.clone());
            }
        }
    }

    pub(super) fn finish(mut self) -> bool {
        self.tx.take();
        if let Some(t) = self.th.take() {
            let _ = t.join();
        }
        self.child.wait().map(|s| s.success()).unwrap_or(false)
    }
}

/// Downsample a native render to `w x h` logical pixels (box filter for the usual 2x).
pub(super) fn to_logical(img: &RgbaImage, w: u32, h: u32) -> Vec<u8> {
    let (iw, ih) = img.dimensions();
    if (iw, ih) == (w, h) {
        return img.as_raw().clone();
    }
    if iw == w * 2 && ih == h * 2 {
        let src = img.as_raw();
        let mut out = vec![0u8; (w * h * 4) as usize];
        for y in 0..h as usize {
            for x in 0..w as usize {
                for c in 0..4 {
                    let at = |dx: usize, dy: usize| {
                        src[((y * 2 + dy) * iw as usize + x * 2 + dx) * 4 + c] as u32
                    };
                    out[(y * w as usize + x) * 4 + c] =
                        ((at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1) + 2) / 4) as u8;
                }
            }
        }
        return out;
    }
    image::imageops::resize(img, w, h, image::imageops::FilterType::Triangle).into_raw()
}

pub(super) fn write_bench(out: &str, draws: &[f32], grabs: &[f32], ticks: usize, wall_s: f32) {
    let clip = std::path::Path::new(out)
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "clip".into());
    let (p50, p95, p99, slow) = crate::frames::summary(draws, BUDGET_MS);
    let slow_ix: Vec<usize> = draws
        .iter()
        .enumerate()
        .filter(|(_, d)| **d > BUDGET_MS)
        .map(|(i, _)| i)
        .collect();
    let (_, g95, _, _) = crate::frames::summary(grabs, BUDGET_MS);
    let max = draws.iter().copied().fold(0., f32::max);
    let json = serde_json::json!({
        "clip": clip,
        "fps_timeline": FPS,
        "ticks": ticks,
        "frames_drawn": draws.len(),
        "wall_s": wall_s,
        "budget_ms": BUDGET_MS,
        "draw_ms_p50": p50, "draw_ms_p95": p95, "draw_ms_p99": p99, "draw_ms_max": max,
        "slow_frames_over_budget": slow,
        "slow_frame_indices": slow_ix,
        "grab_ms_p95": g95,
        "draw_ms": draws,
    });
    let dir = std::path::Path::new("target/bench");
    let _ = std::fs::create_dir_all(dir);
    let _ = std::fs::write(
        dir.join(format!("{clip}.json")),
        serde_json::to_string_pretty(&json).unwrap_or_default(),
    );
    eprintln!(
        "draw ms p50 {p50:.2} p95 {p95:.2} p99 {p99:.2} max {max:.2}; {slow} frame(s) > {BUDGET_MS} ms"
    );
}
