//! The mails about ways into an account.
use super::{Mail, frame, icon_address, sent_by, server_line};
use crate::i18n::{self, Lang, fill};
use crate::mail_html::{Layout, render};

/// A passkey named `name` was added to, or removed from, the account.
pub fn passkey_message(public_url: &str, added: bool, name: &str, lang: Lang) -> Mail {
    let (subject, title, intro) = if added {
        (
            i18n::MAIL_PASSKEY_ADDED_SUBJECT,
            i18n::MAIL_PASSKEY_ADDED_TITLE,
            i18n::MAIL_PASSKEY_ADDED_INTRO,
        )
    } else {
        (
            i18n::MAIL_PASSKEY_REMOVED_SUBJECT,
            i18n::MAIL_PASSKEY_REMOVED_TITLE,
            i18n::MAIL_PASSKEY_REMOVED_INTRO,
        )
    };
    let intro = fill(lang.t(intro), &[("name", name)]);
    let note = lang.t(i18n::MAIL_PASSKEY_NOTE);
    Mail {
        subject: lang.t(subject).to_string(),
        body: format!(
            "{intro}\n\n{note}\n\n{server}\n",
            server = server_line(public_url, lang)
        ),
        html: render(&Layout {
            icon: &icon_address(public_url),
            preview: &intro,
            title: lang.t(title),
            intro: &intro,
            note,
            footer: &sent_by(public_url, lang),
            ..frame(lang)
        }),
    }
}

/// Two-step verification was turned on or off.
pub fn second_factor_message(public_url: &str, on: bool, lang: Lang) -> Mail {
    let (subject, title, intro) = if on {
        (
            i18n::MAIL_SECOND_FACTOR_ON_SUBJECT,
            i18n::MAIL_SECOND_FACTOR_ON_TITLE,
            i18n::MAIL_SECOND_FACTOR_ON_INTRO,
        )
    } else {
        (
            i18n::MAIL_SECOND_FACTOR_OFF_SUBJECT,
            i18n::MAIL_SECOND_FACTOR_OFF_TITLE,
            i18n::MAIL_SECOND_FACTOR_OFF_INTRO,
        )
    };
    let intro = lang.t(intro);
    let note = lang.t(i18n::MAIL_SECOND_FACTOR_NOTE);
    Mail {
        subject: lang.t(subject).to_string(),
        body: format!(
            "{intro}\n\n{note}\n\n{server}\n",
            server = server_line(public_url, lang)
        ),
        html: render(&Layout {
            icon: &icon_address(public_url),
            preview: intro,
            title: lang.t(title),
            intro,
            note,
            footer: &sent_by(public_url, lang),
            ..frame(lang)
        }),
    }
}

/// A password was set or removed.
pub fn password_message(public_url: &str, set: bool, lang: Lang) -> Mail {
    let (subject, title, intro) = if set {
        (
            i18n::MAIL_PASSWORD_SET_SUBJECT,
            i18n::MAIL_PASSWORD_SET_TITLE,
            i18n::MAIL_PASSWORD_SET_INTRO,
        )
    } else {
        (
            i18n::MAIL_PASSWORD_REMOVED_SUBJECT,
            i18n::MAIL_PASSWORD_REMOVED_TITLE,
            i18n::MAIL_PASSWORD_REMOVED_INTRO,
        )
    };
    let intro = lang.t(intro);
    let note = lang.t(i18n::MAIL_PASSWORD_NOTE);
    Mail {
        subject: lang.t(subject).to_string(),
        body: format!(
            "{intro}\n\n{note}\n\n{server}\n",
            server = server_line(public_url, lang)
        ),
        html: render(&Layout {
            icon: &icon_address(public_url),
            preview: intro,
            title: lang.t(title),
            intro,
            note,
            footer: &sent_by(public_url, lang),
            ..frame(lang)
        }),
    }
}
