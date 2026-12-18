//! What a file is, for its preview: a thumbnail for a picture, an icon for the rest. The same
//! table as `apps/web/src/features/files/kind.ts`: change both together.
//! Owns: `has_thumbnail`, `file_icon`. Pure.

/// A picture that can be drawn, by its content type.
pub fn has_thumbnail(content_type: &str) -> bool {
    matches!(
        base(content_type).as_str(),
        "image/png" | "image/jpeg" | "image/gif" | "image/webp"
    )
}

fn base(content_type: &str) -> String {
    let base = content_type.split(';').next().unwrap_or_default();
    base.trim().to_ascii_lowercase()
}

const IMAGE: &str = "file-image";
const VIDEO: &str = "file-video-camera";
const AUDIO: &str = "file-headphone";
const PDF: &str = "file-text";
const SHEET: &str = "file-spreadsheet";
const CODE: &str = "file-code";
const ARCHIVE: &str = "file-archive";
const TEXT: &str = "file-type";
const UNKNOWN: &str = "file";

const EXTENSIONS: [(&str, &str); 8] = [
    (
        IMAGE,
        "png jpg jpeg gif webp heic heif svg bmp tif tiff avif",
    ),
    (VIDEO, "mp4 mov webm m4v mkv avi"),
    (AUDIO, "mp3 wav m4a aac ogg flac"),
    (PDF, "pdf"),
    (SHEET, "csv tsv xls xlsx ods numbers"),
    (
        CODE,
        "json js jsx mjs cjs ts tsx rs py rb go java kt swift c h cpp hpp cs php sh sql html css \
         xml yml yaml toml",
    ),
    (ARCHIVE, "zip gz tgz tar bz2 xz 7z rar"),
    (TEXT, "txt md log rtf doc docx odt pages ppt pptx odp key"),
];

/// Glyph of a file that has no thumbnail. The name wins over the type.
pub fn file_icon(name: &str, content_type: &str) -> &'static str {
    let content_type = base(content_type);
    if has_thumbnail(&content_type) {
        return IMAGE;
    }
    let extension = name.rsplit_once('.').map(|x| x.1.to_ascii_lowercase());
    if let Some((icon, _)) = extension.and_then(|e| {
        EXTENSIONS
            .iter()
            .find(|(_, list)| list.split_whitespace().any(|x| x == e))
    }) {
        return icon;
    }
    match content_type.as_str() {
        "application/pdf" => PDF,
        "application/vnd.ms-excel"
        | "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"
        | "text/csv" => SHEET,
        "application/json" => CODE,
        "application/zip" | "application/gzip" => ARCHIVE,
        "application/msword"
        | "application/vnd.openxmlformats-officedocument.wordprocessingml.document"
        | "application/vnd.openxmlformats-officedocument.presentationml.presentation" => TEXT,
        other => match other.split_once('/').map(|x| x.0) {
            Some("image") => IMAGE,
            Some("video") => VIDEO,
            Some("audio") => AUDIO,
            Some("text") => TEXT,
            _ => UNKNOWN,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds() {
        assert_eq!(file_icon("a.TS", "video/mp2t"), CODE);
        assert_eq!(file_icon("a.csv", "application/vnd.ms-excel"), SHEET);
        assert_eq!(file_icon("a.pdf", ""), PDF);
        assert_eq!(file_icon("noext", "application/zip"), ARCHIVE);
        assert_eq!(file_icon("a.heic", "image/heic"), IMAGE);
        assert_eq!(file_icon("a.bin", "audio/x-thing"), AUDIO);
        assert_eq!(file_icon("a", "application/octet-stream"), UNKNOWN);
        assert!(has_thumbnail("Image/PNG; x=1"));
        assert!(!has_thumbnail("image/heic"));
    }

    /// Every glyph is embedded.
    #[test]
    fn glyphs_exist() {
        let all = EXTENSIONS.iter().map(|x| x.0).chain([UNKNOWN]);
        for name in all {
            let path = format!("icons/{name}.svg");
            let found = gpui::AssetSource::load(&crate::Assets, &path);
            assert!(matches!(found, Ok(Some(_))), "{path}");
        }
    }
}
