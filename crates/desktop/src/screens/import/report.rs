//! The report stage: what was created, what was not, and Undo.
//!
//! Owns: `Tracklet::render_import_report`, `note_text`, the copied report.
//! Depends on: `app::actions::import`.
use super::mapping::note_line;
use super::*;
use crate::data::Note;
use crate::i18n;
use ui::{BtnKind, button};

/// Created issues and skipped rows listed before "and N more".
const LISTED: usize = 6;

/// "3 × Unknown statuses become the team's default: Wat, Soon".
pub(super) fn note_text(n: &Note) -> String {
    let mut text = format!("{} \u{d7} {}", n.count, n.what);
    if !n.examples.is_empty() {
        text.push_str(": ");
        text.push_str(&n.examples.join(", "));
    }
    text
}

impl Tracklet {
    /// How many created issues are still there, and the first `shown` of them as
    /// `(id, "ENG-12 Title")` (a large import is not formatted every frame).
    fn imported(&self, report: &ImportReport, shown: usize) -> (usize, Vec<(Uuid, String)>) {
        self.sync.read(|c| {
            let mut there = report
                .created
                .iter()
                .filter_map(|id| c.pool.get(model::ModelKind::Issue, *id));
            let first: Vec<(Uuid, String)> = there
                .by_ref()
                .take(shown)
                .map(|r| {
                    let line = format!("{} {}", self.lookup.identifier(r), r.str("title"));
                    (r.id, line)
                })
                .collect();
            (first.len() + there.count(), first)
        })
    }

    /// The whole report as text, for the clipboard.
    pub(crate) fn import_report_text(&self) -> Option<String> {
        let ImportStage::Report(r) = &self.import.as_ref()?.stage else {
            return None;
        };
        let (_, there) = self.imported(r, usize::MAX);
        let mut out = i18n::fill(i18n::t(i18n::MAC_IMPORT_REPORT_HEAD), "file", &r.file);
        out = i18n::fill(&out, "count", r.created.len());
        out = i18n::fill(&out, "total", r.planned);
        out.push('\n');
        if let Some(why) = &r.stopped {
            out.push_str(&format!("{why}\n"));
        }
        if let ImportUndo::Done(n) = r.undo {
            out.push_str(&i18n::fill(
                i18n::t(i18n::MAC_IMPORT_REPORT_UNDONE),
                "count",
                n,
            ));
            out.push('\n');
        }
        for (_, line) in &there {
            out.push_str(&format!("{line}\n"));
        }
        for (row, why) in &r.skipped {
            let text = i18n::fill(i18n::t(i18n::MAC_IMPORT_REPORT_ROW_SKIPPED), "row", row);
            out.push_str(&i18n::fill(&text, "why", why));
            out.push('\n');
        }
        for n in &r.notes {
            out.push_str(&format!("{}\n", note_text(n)));
        }
        Some(out)
    }

    pub(super) fn render_import_report(&mut self, cx: &mut Context<Self>) -> Div {
        let t = theme(cx);
        let Some(ImportStage::Report(r)) = self.import.as_ref().map(|i| &i.stage) else {
            return div();
        };
        let (there, first) = self.imported(r, LISTED);
        let (stopped, skipped, notes) = (r.stopped.clone(), r.skipped.clone(), r.notes.clone());
        let (undo, file) = (r.undo, r.file.clone());
        let (written, planned, labels) = (r.created.len(), r.planned, r.labels.len());
        let headline = match undo {
            ImportUndo::Done(n) => i18n::fill(
                i18n::t(if n == 1 {
                    i18n::MAC_IMPORT_UNDONE_ONE
                } else {
                    i18n::MAC_IMPORT_UNDONE_MANY
                }),
                "count",
                n,
            ),
            ImportUndo::Running => i18n::t(i18n::MAC_IMPORT_REMOVING).to_string(),
            ImportUndo::No => {
                let n = there;
                let mut s = i18n::fill(
                    &i18n::fill(
                        i18n::t(if n == 1 {
                            i18n::MAC_IMPORT_CREATED_ONE
                        } else {
                            i18n::MAC_IMPORT_CREATED_MANY
                        }),
                        "count",
                        n,
                    ),
                    "file",
                    &file,
                );
                if labels > 0 {
                    let l = labels;
                    s.push_str(&i18n::fill(
                        i18n::t(if l == 1 {
                            i18n::MAC_IMPORT_WITH_ONE_LABEL
                        } else {
                            i18n::MAC_IMPORT_WITH_LABELS
                        }),
                        "count",
                        l,
                    ));
                }
                s
            }
        };
        let mut lines = vec![];
        if let Some(why) = &stopped {
            lines.push(note_line(
                i18n::fill(
                    &i18n::fill(
                        &i18n::fill(i18n::t(i18n::MAC_IMPORT_WRITTEN_OF), "why", why),
                        "count",
                        written,
                    ),
                    "total",
                    planned,
                ),
                t.colors.warn,
            ));
        }
        // Written but gone again: the server refused them.
        let gone = written.saturating_sub(there);
        if gone > 0 && undo == ImportUndo::No {
            lines.push(note_line(
                i18n::fill(i18n::t(i18n::MAC_IMPORT_GONE), "count", gone),
                t.colors.warn,
            ));
        }
        if undo == ImportUndo::No {
            for (i, (id, line)) in first.iter().enumerate() {
                let id = *id;
                lines.push(
                    div()
                        .id(("import-made", i))
                        .pressable(line.clone())
                        .flex_none()
                        .h(px(22.))
                        .px(px(4.))
                        .flex()
                        .items_center()
                        .rounded_full()
                        .cursor_pointer()
                        .hover_bg(t.colors.row_hover, t.radii.pill)
                        .tab_stop_ring_rounded(t.radii.pill, cx)
                        .text_size(t.text.small)
                        .when(ui::probes_enabled(), |d| {
                            d.child(ui::probe(format!("import-made-{i}")))
                        })
                        .child(div().min_w_0().truncate().child(line.clone()))
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            this.close_overlay(window, cx);
                            this.run_cmd(PaletteCmd::Open(id), window, cx);
                        }))
                        .into_any_element(),
                );
            }
            if there > LISTED {
                lines.push(note_line(
                    i18n::fill(i18n::t(i18n::MAC_IMPORT_AND_MORE), "count", there - LISTED),
                    t.colors.text_tertiary,
                ));
            }
        }
        if !skipped.is_empty() {
            let rows: Vec<String> = skipped
                .iter()
                .take(LISTED)
                .map(|s| s.0.to_string())
                .collect();
            let n = skipped.len();
            let mut rows = rows.join(", ");
            if n > LISTED {
                rows.push_str(", \u{2026}");
            }
            let text = i18n::fill(
                &i18n::fill(
                    i18n::t(if n == 1 {
                        i18n::MAC_IMPORT_ONE_SKIPPED
                    } else {
                        i18n::MAC_IMPORT_MANY_SKIPPED
                    }),
                    "count",
                    n,
                ),
                "rows",
                rows,
            );
            lines.push(note_line(text, t.colors.warn));
        }
        lines.extend(
            notes
                .iter()
                .map(|n| note_line(note_text(n), t.colors.text_tertiary)),
        );
        let undone = undo != ImportUndo::No;
        div()
            .p(px(20.))
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(
                div()
                    .text_size(t.text.body)
                    .font_weight(FontWeight(500.))
                    .child(headline),
            )
            .child(
                div()
                    .id("import-lines")
                    .max_h(px(260.))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .children(lines)
                    .with_scrollbar(),
            )
            .child(
                footer()
                    .child(
                        button(
                            "import-copy",
                            i18n::t(i18n::MAC_IMPORT_COPY_REPORT),
                            BtnKind::Ghost,
                            false,
                            cx,
                        )
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, _, cx| {
                                if let Some(text) = this.import_report_text() {
                                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
                                    this.toasts.push((
                                        i18n::t(i18n::MAC_IMPORT_REPORT_COPIED).into(),
                                        web_time::Instant::now(),
                                    ));
                                    cx.notify();
                                }
                            },
                        )),
                    )
                    .child(div().flex_1())
                    .child(
                        button(
                            "import-undo",
                            i18n::t(i18n::MAC_IMPORT_UNDO_IMPORT),
                            BtnKind::Secondary,
                            undone || there == 0,
                            cx,
                        )
                        .tooltip_with_shortcut(
                            i18n::t(i18n::MAC_IMPORT_DELETE_THE_IMPORTED_ISSUES_INCLUDING_CHANGES),
                            None,
                        )
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, window, cx| {
                                this.focus_import(window, cx);
                                this.undo_import(cx)
                            },
                        )),
                    )
                    .child(
                        button(
                            "import-another",
                            i18n::t(i18n::MAC_IMPORT_IMPORT_ANOTHER),
                            BtnKind::Secondary,
                            false,
                            cx,
                        )
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, window, cx| {
                                this.focus_import(window, cx);
                                this.restart_import(cx)
                            },
                        )),
                    )
                    .child(
                        button(
                            "import-done",
                            i18n::t(i18n::MAC_IMPORT_DONE),
                            BtnKind::Primary,
                            false,
                            cx,
                        )
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, window, cx| this.dismiss_import(window, cx),
                        )),
                    ),
            )
    }
}
