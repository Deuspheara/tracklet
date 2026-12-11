//! CSV import, the file: choose it (the system's panel, or the browser's picker), read and parse
//! it off the UI thread, then hand its columns to the mapping stage (`import.rs`).
//! Owns: `impl Tracklet` methods for this concern. Entry points: choose_import_file,
//! load_import_file (desktop).
//! Not allowed: rendering, writing issues.
use crate::app::{ImportMapping, ImportStage, Tracklet};
use crate::data::*;
use crate::i18n;
use gpui::Context;
#[cfg(not(target_family = "wasm"))]
use gpui::PathPromptOptions;
#[cfg(not(target_family = "wasm"))]
use std::io::Read as _;
#[cfg(not(target_family = "wasm"))]
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn too_big() -> String {
    i18n::fill(
        i18n::t(i18n::MAC_IMPORT_FILE_TOO_LARGE),
        "size",
        MAX_FILE_BYTES >> 20,
    )
}

/// A [`CsvError`] in the reader's language.
fn csv_message(e: CsvError) -> String {
    match e {
        CsvError::Empty => i18n::t(i18n::MAC_IMPORT_CSV_EMPTY).into(),
        CsvError::Binary => i18n::t(i18n::MAC_IMPORT_CSV_BINARY).into(),
        CsvError::TooManyRows => {
            i18n::fill(i18n::t(i18n::MAC_IMPORT_CSV_TOO_MANY_ROWS), "max", MAX_ROWS)
        }
        CsvError::TooManyColumns => i18n::fill(
            i18n::t(i18n::MAC_IMPORT_CSV_TOO_MANY_COLUMNS),
            "max",
            MAX_COLUMNS,
        ),
        CsvError::UnterminatedQuote(line) => {
            i18n::fill(i18n::t(i18n::MAC_IMPORT_CSV_QUOTE), "line", line)
        }
    }
}

/// Parse the bytes of a reasonably sized file.
fn parse_table(bytes: &[u8]) -> Result<(Table, bool), String> {
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err(too_big());
    }
    let (text, lossy) = decode(bytes);
    let table = parse(&text).map_err(csv_message)?;
    Ok((table, lossy))
}

/// Read and parse `path`, refusing what is not a reasonably sized regular file.
#[cfg(not(target_family = "wasm"))]
fn read_table(path: &Path) -> Result<(Table, bool), String> {
    let cannot = |e: std::io::Error| i18n::fill(i18n::t(i18n::MAC_IMPORT_CANNOT_READ), "error", e);
    if !std::fs::metadata(path).map_err(cannot)?.is_file() {
        return Err(i18n::t(i18n::MAC_IMPORT_NOT_AFILE).into());
    }
    let mut bytes = vec![];
    std::fs::File::open(path)
        .map_err(cannot)?
        .take(MAX_FILE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(cannot)?;
    parse_table(&bytes)
}

impl Tracklet {
    /// Ask for a file with the browser's picker.
    #[cfg(target_family = "wasm")]
    pub fn choose_import_file(&mut self, cx: &mut Context<Self>) {
        let picked = crate::platform::pick_files(".csv,text/csv", false);
        cx.spawn(async move |this, cx| {
            let Some(f) = picked.await.into_iter().next() else {
                return;
            };
            this.update(cx, |t, cx| t.import_picked(f, cx)).ok();
        })
        .detach();
    }

    /// Read a file the browser handed over (picked or dropped).
    #[cfg(target_family = "wasm")]
    pub(crate) fn import_picked(
        &mut self,
        file: crate::platform::PickedFile,
        cx: &mut Context<Self>,
    ) {
        let (size, bytes) = (file.size as u64, file.bytes);
        self.load_import(file.name, cx, move || {
            if size > MAX_FILE_BYTES {
                return Err(too_big());
            }
            parse_table(&bytes)
        })
    }

    /// Ask for a file with the system's open panel.
    #[cfg(not(target_family = "wasm"))]
    pub fn choose_import_file(&mut self, cx: &mut Context<Self>) {
        let asked = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(i18n::t(i18n::MAC_IMPORT_CHOOSE_BUTTON).into()),
        });
        cx.spawn(async move |this, cx| {
            let chosen = match asked.await {
                Ok(Ok(Some(paths))) => paths.into_iter().next(),
                _ => None,
            };
            if let Some(path) = chosen {
                this.update(cx, |t, cx| t.load_import_file(path, cx)).ok();
            }
        })
        .detach();
    }

    /// Read `path` in the background, then show its columns.
    #[cfg(not(target_family = "wasm"))]
    pub fn load_import_file(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let file = path
            .file_name()
            .map_or(String::new(), |n| n.to_string_lossy().into_owned());
        self.load_import(file, cx, move || read_table(&path));
    }

    /// Run `read` in the background, then show the columns of the table it gives.
    fn load_import(
        &mut self,
        file: String,
        cx: &mut Context<Self>,
        read: impl FnOnce() -> Result<(Table, bool), String> + Send + 'static,
    ) {
        let Some(i) = &mut self.import else { return };
        if matches!(i.stage, ImportStage::Running(_)) {
            return;
        }
        i.generation += 1;
        i.menu = None;
        i.dismissed = false;
        i.stage = ImportStage::Reading { file: file.clone() };
        let generation = i.generation;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let read = cx.background_executor().spawn(async move { read() }).await;
            this.update(cx, |t, cx| {
                let Some(i) = t.import.as_mut().filter(|i| i.generation == generation) else {
                    return;
                };
                match read {
                    Ok((table, lossy)) => {
                        let columns = auto_map(&table.headers);
                        i.stage = ImportStage::Mapping(Box::new(ImportMapping {
                            file,
                            table: Arc::new(table),
                            columns,
                            plan: None,
                            lossy,
                        }));
                        t.replan_import(cx);
                    }
                    Err(error) => {
                        i.stage = ImportStage::Pick { error: Some(error) };
                        cx.notify();
                    }
                }
            })
            .ok();
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    #[test]
    fn only_regular_files_of_sane_size_are_read() {
        let dir = std::env::temp_dir().join(format!("tracklet-import-{}", Uuid::now_v7()));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(read_table(&dir).unwrap_err().contains("not a file"));
        assert!(
            read_table(&dir.join("missing"))
                .unwrap_err()
                .contains("Cannot read")
        );
        let big = dir.join("big.csv");
        let file = std::fs::File::create(&big).unwrap();
        file.set_len(MAX_FILE_BYTES + 1).unwrap();
        assert!(read_table(&big).unwrap_err().contains("larger than"));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
