//! Files that came from someone else: their names are cleaned, their copies on disk are marked as
//! downloaded, and only plain documents and media are opened.
//!
//! Owns: `safe_file_name`, `save_download`, `Handoff`.
//! Entry points: `Tracklet::open_attachment`, the agent hand-off's copies of attached files.
//! Not allowed: network or UI.

/// Longest cleaned name in bytes: room under the file system's 255 for a prefix.
const MAX_NAME: usize = 200;
/// Name of a file whose own name leaves nothing usable.
const NAMELESS: &str = "attachment";

/// `name` as a plain file name: its last part only, never hidden, without control or invisible
/// direction characters, and short enough for the file system.
pub(crate) fn safe_file_name(name: &str) -> String {
    let last = name.rsplit(['/', '\\']).next().unwrap_or_default();
    let shown: String = last
        .chars()
        .filter(|&c| !c.is_control() && !reorders_or_hides(c))
        .collect();
    let trimmed = shown
        .trim_start_matches(|c: char| c == '.' || c.is_whitespace())
        .trim_end_matches(|c: char| c == '.' || c.is_whitespace());
    if trimmed.is_empty() {
        return NAMELESS.into();
    }
    if trimmed.len() <= MAX_NAME {
        return trimmed.into();
    }
    // Keep the extension, which says what the file is.
    let (stem, extension) = match trimmed.rsplit_once('.') {
        Some((stem, e)) if e.len() < 20 => (stem, format!(".{e}")),
        _ => (trimmed, String::new()),
    };
    let mut end = MAX_NAME - extension.len();
    while !stem.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}{extension}", &stem[..end])
}

/// Zero-width and bidirectional marks: they make a name read as another one.
fn reorders_or_hides(c: char) -> bool {
    matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}')
}

#[cfg(not(target_family = "wasm"))]
pub(crate) use disk::{Handoff, save_download};

#[cfg(not(target_family = "wasm"))]
mod disk {
    use super::safe_file_name;
    use std::io;
    use std::path::{Path, PathBuf};

    /// Kinds that are only shown by their viewer. Anything else may run or change something.
    const OPENABLE: &[&str] = &[
        "bmp", "csv", "doc", "docx", "gif", "heic", "jpeg", "jpg", "json", "log", "m4a",
        "markdown", "md", "mov", "mp3", "mp4", "pdf", "png", "ppt", "pptx", "tif", "tiff", "txt",
        "wav", "webm", "webp", "xls", "xlsx",
    ];

    /// What to do with a saved file.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(crate) enum Handoff {
        /// Open it in its default viewer.
        Open,
        /// Only show it in the file manager.
        Reveal,
    }

    fn handoff(name: &str) -> Handoff {
        let extension = Path::new(name).extension().and_then(|e| e.to_str());
        match extension {
            Some(e) if OPENABLE.contains(&e.to_ascii_lowercase().as_str()) => Handoff::Open,
            _ => Handoff::Reveal,
        }
    }

    /// Write `bytes` into `dir` under the cleaned form of `name`, marked as downloaded. A copy
    /// that cannot be marked is removed: it must not be left to open without the system's checks.
    pub(crate) fn save_download(
        dir: &Path,
        name: &str,
        bytes: &[u8],
    ) -> io::Result<(PathBuf, Handoff)> {
        let name = safe_file_name(name);
        std::fs::create_dir_all(dir)?;
        let path = dir.join(&name);
        std::fs::write(&path, bytes)?;
        if let Err(e) = quarantine(&path) {
            let _ = std::fs::remove_file(&path);
            return Err(e);
        }
        Ok((path, handoff(&name)))
    }

    /// Set the attribute a browser sets on a download, so Gatekeeper checks what is run from it.
    #[cfg(target_os = "macos")]
    fn quarantine(path: &Path) -> io::Result<()> {
        let now = web_time::SystemTime::now()
            .duration_since(web_time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let status = std::process::Command::new("/usr/bin/xattr")
            .args(["-w", "com.apple.quarantine"])
            .arg(format!("0081;{now:x};Tracklet;"))
            .arg(path)
            .status()?;
        if status.success() {
            Ok(())
        } else {
            Err(io::Error::other("could not mark the file as downloaded"))
        }
    }

    #[cfg(not(target_os = "macos"))]
    fn quarantine(_: &Path) -> io::Result<()> {
        Ok(())
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        fn scratch(case: &str) -> PathBuf {
            let dir = std::env::temp_dir()
                .join(format!("tracklet-download-{case}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            dir
        }

        #[test]
        fn a_hostile_name_stays_inside_the_folder() {
            let root = scratch("inside");
            let dir = root.join("open").join("id");
            let outside = root.join("outside");
            for name in [
                "../../outside",
                outside.to_str().expect("utf-8"),
                "..\\..\\outside",
                "..",
                "",
            ] {
                let (path, _) = save_download(&dir, name, b"x").expect("saved");
                assert_eq!(path.parent(), Some(dir.as_path()), "{name:?}");
                assert!(!outside.exists(), "{name:?}");
            }
            let _ = std::fs::remove_dir_all(root);
        }

        #[test]
        fn only_documents_and_media_open() {
            for name in ["a.pdf", "photo.JPG", "notes.md", "sheet.xlsx", "clip.mov"] {
                assert_eq!(handoff(name), Handoff::Open, "{name}");
            }
            for name in [
                "a.terminal",
                "a.command",
                "a.app",
                "a.pkg",
                "a.dmg",
                "a.sh",
                "a.html",
                "a.svg",
                "a.webloc",
                "a.fileloc",
                "a.inetloc",
                "a.docm",
                "a.zip",
                "a.pdf.terminal",
                "Makefile",
                "pdf",
            ] {
                assert_eq!(handoff(name), Handoff::Reveal, "{name}");
            }
        }

        #[cfg(target_os = "macos")]
        #[test]
        fn a_saved_file_is_marked_as_downloaded() {
            let dir = scratch("mark");
            let (path, _) = save_download(&dir, "report.pdf", b"x").expect("saved");
            let read = std::process::Command::new("/usr/bin/xattr")
                .args(["-p", "com.apple.quarantine"])
                .arg(&path)
                .output()
                .expect("xattr");
            let value = String::from_utf8_lossy(&read.stdout);
            assert!(value.starts_with("0081;"), "{value:?}");
            assert!(value.trim_end().ends_with(";Tracklet;"), "{value:?}");
            // Saving it again (a second click) keeps the mark.
            save_download(&dir, "report.pdf", b"y").expect("saved again");
            assert_eq!(std::fs::read(&path).expect("read"), b"y");
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_keeps_only_its_visible_last_part() {
        for (given, want) in [
            ("report.pdf", "report.pdf"),
            ("Floor plan v2.pdf", "Floor plan v2.pdf"),
            ("../../../.zshrc", "zshrc"),
            ("/Users/someone/Library/LaunchAgents/x.plist", "x.plist"),
            ("a\\b\\c.txt", "c.txt"),
            (".hidden", "hidden"),
            (" . .env. ", "env"),
            ("a\n\0b.txt", "ab.txt"),
            ("invoice\u{202e}fdp.terminal", "invoicefdp.terminal"),
            ("..", NAMELESS),
            ("folder/", NAMELESS),
            ("", NAMELESS),
        ] {
            assert_eq!(safe_file_name(given), want, "{given:?}");
        }
    }

    #[test]
    fn a_long_name_is_cut_and_keeps_its_extension() {
        let cut = safe_file_name(&format!("{}.pdf", "é".repeat(300)));
        assert!(cut.len() <= MAX_NAME && cut.ends_with(".pdf"), "{cut}");
        assert!(safe_file_name(&"x".repeat(300)).len() == MAX_NAME);
    }
}
