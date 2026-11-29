//! `--route import [--state mapping|menu|running|report|error]`: the CSV import dialog over the
//! team list, each stage set up directly (`mapping` from a small built-in file).
//!
//! Owns: `import_state`. Called from `routes`.
//! Not allowed: window creation or saving.
use crate::app::{
    ImportMapping, ImportMenu, ImportProgress, ImportReport, ImportStage, ImportUndo, Tracklet,
};
use crate::data::{CsvError, Note, auto_map, parse, plan};
use gpui::{Context, Window};
use std::sync::Arc;

const SAMPLE: &str = "ID,Team,Title,Description,Status,Estimate,Priority,Assignee,Labels,Due Date,Sprint\r\n\
APP-41,Mobile,Crash when the keyboard opens over a sheet,\"Steps: open a sheet, tap the field\",In Progress,3,Urgent,ada@acme.dev,\"Bug, iOS\",2025-07-01,34\r\n\
APP-42,Mobile,Cache avatars on disk,,Todo,2,Medium,grace@acme.dev,Performance,,34\r\n\
APP-43,Mobile,Dark mode for onboarding,,Triage,L,Low,nobody@elsewhere.dev,Design,someday,35\r\n\
APP-44,Mobile,,,Todo,,,,,,35\r\n";

/// Handle the `import` route. `false` for any other route.
pub(super) fn import_state(
    t: &mut Tracklet,
    route: &str,
    state: Option<&str>,
    window: &mut Window,
    cx: &mut Context<Tracklet>,
) -> bool {
    if route != "import" {
        return false;
    }
    t.open_import(window, cx);
    match state {
        // Set up directly: a still frame does not wait for the background reader.
        Some("mapping" | "menu") => {
            let Ok(table) = parse(SAMPLE) else {
                return true;
            };
            let columns = auto_map(&table.headers);
            let context = t.import.as_ref().and_then(|i| t.import_context(i.team));
            let planned = context.map(|c| Arc::new(plan(&table, &columns, &c, false)));
            if let Some(i) = &mut t.import {
                i.stage = ImportStage::Mapping(Box::new(ImportMapping {
                    file: "mobile-backlog.csv".into(),
                    table: Arc::new(table),
                    columns,
                    plan: planned,
                    lossy: false,
                }));
                i.menu = (state == Some("menu")).then_some(ImportMenu::Column(1));
            }
        }
        Some("error") => {
            if let Some(i) = &mut t.import {
                let why = CsvError::UnterminatedQuote(2).to_string();
                i.stage = ImportStage::Pick { error: Some(why) };
            }
        }
        Some("running") => {
            if let Some(i) = &mut t.import {
                i.stage = ImportStage::Running(ImportProgress {
                    done: 700,
                    total: 1240,
                    stop: false,
                });
            }
        }
        Some("report") => {
            let created: Vec<_> = t.query.ids().iter().copied().take(9).collect();
            if let Some(i) = &mut t.import {
                let note = |what: &'static str, count, examples: &[&str]| Note {
                    what,
                    count,
                    examples: examples.iter().map(|s| s.to_string()).collect(),
                };
                i.stage = ImportStage::Report(Box::new(ImportReport {
                    file: "mobile-backlog.csv".into(),
                    labels: vec![uuid::Uuid::nil()],
                    planned: created.len(),
                    created,
                    skipped: vec![(5, "no title")],
                    notes: vec![
                        note(
                            "Unknown assignees are left unassigned",
                            1,
                            &["nobody@elsewhere.dev"],
                        ),
                        note("Unreadable due dates are left empty", 1, &["someday"]),
                    ],
                    stopped: None,
                    undo: ImportUndo::No,
                }));
            }
        }
        _ => {}
    }
    true
}
