//! CSV import dialog: choose a file, map its columns, read the dry run, watch it being written
//! and read the report (with Undo).
//!
//! Owns: `Tracklet::render_import_overlay`.
//! Entry points: `render_import_overlay` (called from `root_view` for `Overlay::Import`).
//! Depends on: `app::actions::import`, `mapping`, `report`, `shared::modal`.
//! Not allowed: reading files or writing issues (see `app/actions/import.rs`).
mod mapping;
mod report;

use super::*;
use crate::i18n;
use gpui::Div;
use ui::{BtnKind, button};

/// Width of the dialog.
const WIDTH: f32 = 640.;

impl Tracklet {
    /// The dialog over its scrim.
    pub(crate) fn render_import_overlay(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let Some(state) = &self.import else {
            return div().into_any_element();
        };
        let focus = state.focus.clone();
        let (title, content): (&str, Div) = match &state.stage {
            ImportStage::Pick { error } => {
                let error = error.clone();
                (
                    i18n::t(i18n::MAC_IMPORT_IMPORT_ISSUES_FROM_CSV),
                    self.render_import_pick(error, cx),
                )
            }
            ImportStage::Reading { file } => {
                let line = i18n::fill(i18n::t(i18n::MAC_IMPORT_READING), "file", file);
                (
                    i18n::t(i18n::MAC_IMPORT_IMPORT_ISSUES_FROM_CSV),
                    render_waiting(line, cx),
                )
            }
            ImportStage::Mapping(_) => (
                i18n::t(i18n::MAC_IMPORT_IMPORT_ISSUES_FROM_CSV),
                self.render_import_mapping(cx),
            ),
            ImportStage::Running(p) => {
                let p = *p;
                (
                    i18n::t(i18n::MAC_IMPORT_IMPORTING),
                    self.render_import_progress(p, cx),
                )
            }
            ImportStage::Report(_) => (
                i18n::t(i18n::MAC_IMPORT_IMPORT_REPORT),
                self.render_import_report(cx),
            ),
        };
        let header = div()
            .h(px(44.))
            .flex_none()
            .pl(px(20.))
            .pr(px(14.))
            .flex()
            .items_center()
            .justify_between()
            .border_b_1()
            .border_color(t.colors.border_subtle)
            .text_size(t.text.body)
            .font_weight(FontWeight(500.))
            .child(title)
            .child(
                icon_btn("import-close", "x", cx)
                    .accessibility_label(i18n::t(i18n::MAC_IMPORT_CLOSE))
                    .when(ui::probes_enabled(), |d| {
                        d.child(ui::probe("import-close".to_string()))
                    })
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.close_overlay(window, cx)
                    })),
            );
        let body = div()
            // Bare keys stay in the dialog (like the other custom-key popups).
            .key_context("FxMenu")
            .track_focus(&focus)
            .capture_key_down(cx.listener(|this, ev: &gpui::KeyDownEvent, window, cx| {
                // An open dropdown takes its own keys.
                if this.import.as_ref().is_none_or(|i| i.menu.is_some()) {
                    return;
                }
                let k = &ev.keystroke;
                if k.key == "escape" {
                    this.close_overlay(window, cx);
                    cx.stop_propagation();
                } else if k.key == "enter" && k.modifiers.platform {
                    this.import_primary_action(window, cx);
                    cx.stop_propagation();
                }
            }))
            .flex()
            .flex_col()
            .text_color(t.colors.text)
            .child(header)
            .child(content);
        self.render_modal(
            cx,
            i18n::t(i18n::MAC_IMPORT_IMPORT_ISSUES),
            WIDTH,
            px(80.),
            body,
        )
    }

    /// A stage change replaces the focused button: give the keyboard back to the dialog first.
    fn focus_import(&self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(i) = &self.import {
            window.focus(&i.focus, cx);
        }
    }

    /// ⌘↵: whatever the dialog's primary button does now.
    fn import_primary_action(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus_import(window, cx);
        match self.import.as_ref().map(|i| &i.stage) {
            Some(ImportStage::Pick { .. }) => self.choose_import_file(cx),
            Some(ImportStage::Mapping(_)) => self.run_import(cx),
            Some(ImportStage::Report(_)) => self.dismiss_import(window, cx),
            _ => {}
        }
    }

    fn render_import_pick(&mut self, error: Option<String>, cx: &mut Context<Self>) -> Div {
        let t = theme(cx);
        let team = self.render_import_team(cx);
        let muted = |text: &'static str| {
            div()
                .text_size(t.text.body)
                .line_height(px(20.))
                .text_color(t.colors.text_tertiary)
                .child(text)
        };
        div()
            .p(px(20.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(muted(
                "Columns named as in Linear\u{2019}s export (Title, Description, Status, \
                 Priority, Estimate, Assignee, Labels, Project, Due Date, Created, ID, Parent \
                 issue) are matched for you, and you can change them before anything is created.",
            ))
            .child(muted(i18n::t(i18n::MAC_IMPORT_CSV_LIMITS)))
            .child(team)
            .children(error.map(|e| ui::field_error(e, cx)))
            .child(
                footer().child(div().flex_1()).child(
                    button(
                        "import-choose",
                        i18n::t(i18n::MAC_IMPORT_CHOOSE_FILE),
                        BtnKind::Primary,
                        false,
                        cx,
                    )
                    .on_click(cx.listener(
                        |this, _: &ClickEvent, window, cx| {
                            this.focus_import(window, cx);
                            this.choose_import_file(cx)
                        },
                    )),
                ),
            )
    }

    fn render_import_progress(&self, p: ImportProgress, cx: &mut Context<Self>) -> Div {
        let t = theme(cx);
        let part = p.done as f32 / p.total.max(1) as f32;
        div()
            .p(px(20.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(div().text_size(t.text.body).child(i18n::fill(
                &i18n::fill(i18n::t(i18n::MAC_IMPORT_PROGRESS_OF), "done", p.done),
                "total",
                p.total,
            )))
            .child(ui::progress_bar(
                "import-progress",
                part,
                WIDTH - 40.,
                6.,
                cx,
            ))
            .child(
                div()
                    .text_size(t.text.small)
                    .text_color(t.colors.text_tertiary)
                    .child(i18n::t(i18n::MAC_IMPORT_YOU_CAN_CLOSE_THIS_DIALOG_THE)),
            )
            .child(
                footer().child(div().flex_1()).child(
                    button(
                        "import-stop",
                        if p.stop {
                            i18n::t(i18n::MAC_IMPORT_STOPPING)
                        } else {
                            i18n::t(i18n::MAC_IMPORT_STOP)
                        },
                        BtnKind::Secondary,
                        p.stop,
                        cx,
                    )
                    .on_click(cx.listener(
                        |this, _: &ClickEvent, window, cx| {
                            this.focus_import(window, cx);
                            this.stop_import(cx)
                        },
                    )),
                ),
            )
    }
}

/// Button row at the bottom of a stage.
fn footer() -> Div {
    div().mt(px(4.)).flex().items_center().gap(px(8.))
}

/// A spinner and a line of text.
fn render_waiting(line: String, cx: &App) -> Div {
    let t = theme(cx);
    div()
        .h(px(96.))
        .px(px(20.))
        .flex()
        .items_center()
        .gap(px(10.))
        .text_size(t.text.body)
        .text_color(t.colors.text_secondary)
        .child(ui::spinner(16., t.colors.text_tertiary))
        .child(div().min_w_0().truncate().child(line))
}
