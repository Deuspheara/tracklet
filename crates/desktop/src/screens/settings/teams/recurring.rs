//! A team's recurring issues: what repeats, how often and when next, with editing and
//! stopping.
//!
//! Owns: `render_team_recurring`, `open_recurrence_dialog`, `render_recurrence_dialog`,
//! `submit_recurrence_dialog`. Entry points: the team detail page and the settings dialog.
//! Depends on: `app/actions/recurrence.rs`.
use super::*;
use crate::data::CADENCES;
use crate::i18n;
use crate::screens::projects::{iso_day, parse_day};
use model::{ModelKind, RecurringIssue, next_occurrence};

/// The due date of the next issue a rule will file.
fn next_due(r: &RecurringIssue) -> i64 {
    next_occurrence(r.anchor, r.unit, r.every, r.last_due.max(today() - 1))
}

impl Tracklet {
    pub(crate) fn render_team_recurring(
        &mut self,
        team: Uuid,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let rules = self.recurrences(team);
        let mut rows: Vec<AnyElement> = vec![];
        for (i, r) in rules.iter().enumerate() {
            let (id, title) = (r.id, r.title.clone());
            let about = i18n::fill(
                &i18n::fill(
                    &i18n::fill(
                        i18n::t(i18n::MAC_SETTINGS_RECURRING_ABOUT),
                        "cadence",
                        cadence_text(r.unit, r.every),
                    ),
                    "due",
                    fmt_day(next_due(r)),
                ),
                "last",
                fmt_day(r.last_due),
            );
            let edit = button(
                ("recurrence-edit", i),
                i18n::t(i18n::MAC_SETTINGS_EDIT),
                BtnKind::Secondary,
                false,
                cx,
            )
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.open_recurrence_dialog(team, id, window, cx)
            }));
            let stop = button(
                ("recurrence-stop", i),
                i18n::t(i18n::MAC_SETTINGS_STOP),
                BtnKind::Secondary,
                false,
                cx,
            )
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.stop_recurrence(id, cx)));
            let stop = self
                .may_delete(ModelKind::RecurringIssue, id)
                .then_some(stop);
            let buttons = div().flex().gap(px(8.)).child(edit).children(stop);
            rows.push(
                setting_row(&title, Some(&about), buttons.into_any_element(), cx)
                    .into_any_element(),
            );
        }
        if rows.is_empty() {
            let how = i18n::t(i18n::MAC_SETTINGS_CHOOSE_REPEAT_IN_THE_COMPOSER_OR);
            rows.push(
                setting_row(
                    i18n::t(i18n::MAC_SETTINGS_NOTHING_REPEATS_YET),
                    Some(how),
                    div().into_any_element(),
                    cx,
                )
                .into_any_element(),
            );
        }
        div()
            .child(section_head(
                i18n::t(i18n::MAC_SETTINGS_RECURRING_ISSUES),
                None,
                cx,
            ))
            .child(card(rows, cx))
            .into_any_element()
    }

    pub(crate) fn open_recurrence_dialog(
        &mut self,
        team: Uuid,
        id: Uuid,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(r) = self.recurrences(team).into_iter().find(|r| r.id == id) else {
            return;
        };
        let (title, next) = (r.title.clone(), iso_day(next_due(&r)));
        self.settings
            .name
            .input
            .update(cx, |i, cx| i.set_text(&title, cx));
        self.settings
            .date
            .input
            .update(cx, |i, cx| i.set_text(&next, cx));
        self.settings.error = None;
        self.settings.dialog = Some(Dialog::Recurrence {
            team,
            id,
            cadence: (r.unit, r.every),
        });
        focus_input(&self.settings.name.input.clone(), window, cx);
        cx.notify();
    }

    pub(crate) fn render_recurrence_dialog(
        &mut self,
        team: Uuid,
        id: Uuid,
        cadence: (i64, i64),
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let error = self.settings.error.clone();
        let empty = self.settings.name.input.read(cx).text().trim().is_empty();
        let heading = |text: &'static str| {
            div()
                .mt(px(16.))
                .mb(px(8.))
                .text_size(t.text.body)
                .font_weight(FontWeight(500.))
                .child(text)
        };
        let mut choices = div().flex().flex_wrap().gap(px(6.));
        for (i, c) in CADENCES.into_iter().enumerate() {
            let label = cadence_text(c.0, c.1);
            let kind = if cadence == c {
                BtnKind::Primary
            } else {
                BtnKind::Secondary
            };
            let choice = button(("cadence", i), label, kind, false, cx).on_click(cx.listener(
                move |this, _: &ClickEvent, _, cx| {
                    this.settings.dialog = Some(Dialog::Recurrence {
                        team,
                        id,
                        cadence: c,
                    });
                    cx.notify();
                },
            ));
            choices = choices.child(choice);
        }
        dialog_card(
            480.,
            i18n::t(i18n::MAC_SETTINGS_RECURRING_ISSUE),
            self.render_dialog_close_button(cx),
            cx,
        )
        .child(
            div()
                .px(px(20.))
                .pb(px(20.))
                .child(heading(i18n::t(i18n::MAC_SETTINGS_TITLE)))
                .child(text_field(
                    "recurrence-title",
                    self.settings.name.focused,
                    &self.settings.name.input,
                    None,
                    None,
                    FieldState::default(),
                    None,
                    cx,
                ))
                .child(heading(i18n::t(i18n::MAC_SETTINGS_REPEATS)))
                .child(choices)
                .child(heading(i18n::t(i18n::MAC_SETTINGS_NEXT_ISSUE_DUE)))
                .child(text_field(
                    "recurrence-next",
                    self.settings.date.focused,
                    &self.settings.date.input,
                    None,
                    None,
                    FieldState {
                        error: error.is_some(),
                        disabled: false,
                    },
                    None,
                    cx,
                ))
                .children(error.map(|e| field_error(e, cx)))
                .child(self.render_dialog_footer(
                    None,
                    i18n::t(i18n::MAC_SETTINGS_SAVE),
                    BtnKind::Primary,
                    empty,
                    cx,
                )),
        )
        .into_any_element()
    }

    pub(crate) fn submit_recurrence_dialog(
        &mut self,
        team: Uuid,
        id: Uuid,
        cadence: (i64, i64),
        cx: &mut Context<Self>,
    ) {
        let title = self.settings.name.input.read(cx).text().trim().to_string();
        let typed = self.settings.date.input.read(cx).text().trim().to_string();
        let Some(r) = self.recurrences(team).into_iter().find(|r| r.id == id) else {
            return self.close_settings_dialog(cx);
        };
        let after = r.last_due.max(today() - 1);
        let next = parse_day(&typed).filter(|d| *d > after);
        let Some(next) = next else {
            let why = i18n::fill(
                i18n::t(i18n::MAC_SETTINGS_TYPE_DATE),
                "date",
                iso_day(after),
            );
            self.settings.error = Some(why);
            cx.notify();
            return;
        };
        if title.is_empty() {
            return;
        }
        self.save_recurrence(id, &title, cadence, next, cx);
        self.close_settings_dialog(cx);
    }
}
