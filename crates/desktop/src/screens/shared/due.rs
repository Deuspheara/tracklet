//! Due-date presentation shared by the detail rail, create chips and pickers: label and urgency tone.
//!
//! Owns: `due_label`, `due_tone`, `DueTone`.
//! Entry points: `due_label(day, today)`, `due_tone(day, today)`, `DueTone::color`.
//! Depends on: `app::date_parse`, `data::fmt_day`, theme tokens (overdue = danger, soon = warn).
use crate::app::date_parse::weekday;
use crate::data::fmt_day;
use crate::i18n;
use gpui::Hsla;
use ui::Theme;

/// How urgent a due date is.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum DueTone {
    /// Before today.
    Overdue,
    /// Today or within the next two days.
    Soon,
    /// Further away.
    Calm,
}

impl DueTone {
    /// Text colour token of the tone.
    pub fn color(self, t: &Theme) -> Hsla {
        match self {
            DueTone::Overdue => t.colors.danger,
            DueTone::Soon => t.colors.warn,
            DueTone::Calm => t.colors.text_secondary,
        }
    }
}

/// Urgency of `day` seen from `today`.
pub(crate) fn due_tone(day: i64, today: i64) -> DueTone {
    match day - today {
        i64::MIN..=-1 => DueTone::Overdue,
        0..=2 => DueTone::Soon,
        _ => DueTone::Calm,
    }
}

/// "Today", "Tomorrow", "Yesterday", a weekday for the coming week, else "Dec 12".
pub(crate) fn due_label(day: i64, today: i64) -> String {
    const DAYS: [i18n::Msg; 7] = [
        i18n::MAC_SERVICES_DUE_MON,
        i18n::MAC_SERVICES_DUE_TUE,
        i18n::MAC_SERVICES_DUE_WED,
        i18n::MAC_SERVICES_DUE_THU,
        i18n::MAC_SERVICES_DUE_FRI,
        i18n::MAC_SERVICES_DUE_SAT,
        i18n::MAC_SERVICES_DUE_SUN,
    ];
    match day - today {
        0 => i18n::t(i18n::MAC_SERVICES_TODAY).into(),
        1 => i18n::t(i18n::MAC_SERVICES_TOMORROW).into(),
        -1 => i18n::t(i18n::MAC_SERVICES_YESTERDAY).into(),
        2..=6 => i18n::t(DAYS[weekday(day) as usize]).into(),
        _ => fmt_day(day),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tone_thresholds() {
        assert_eq!(due_tone(9, 10), DueTone::Overdue);
        assert_eq!(due_tone(10, 10), DueTone::Soon);
        assert_eq!(due_tone(12, 10), DueTone::Soon);
        assert_eq!(due_tone(13, 10), DueTone::Calm);
    }

    #[test]
    fn labels_are_relative_near_today() {
        assert_eq!(due_label(100, 100), "Today");
        assert_eq!(due_label(101, 100), "Tomorrow");
        assert_eq!(due_label(99, 100), "Yesterday");
        assert_eq!(due_label(102, 100).len(), 3);
    }
}
