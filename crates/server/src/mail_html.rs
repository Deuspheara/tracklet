//! The look of Tracklet's mails: one frame mail clients render alike (tables, inline styles, one
//! small icon, no web fonts, a dark variant where the client supports it) and the blocks inside
//! it.
//!
//! Owns: `Layout`, `render`. Every value is escaped here. Not allowed: wording of a particular
//! mail (that is `mail`).

/// One line of a list: what happened to what, and where it opens.
#[derive(Clone, Debug)]
pub struct Entry {
    pub title: String,
    pub detail: String,
    pub url: String,
}

/// What one mail shows, top to bottom. Empty strings and `None` leave a block out.
#[derive(Default)]
pub struct Layout<'a> {
    /// The language of the words (`en`, `fr`).
    pub lang: &'a str,
    /// What stands before the button's address, repeated as text.
    pub fallback: &'a str,
    /// Address of the app icon next to the name (left out where images are blocked).
    pub icon: &'a str,
    /// The line inboxes show after the subject.
    pub preview: &'a str,
    pub title: &'a str,
    pub intro: &'a str,
    /// A short code to type, shown large.
    pub code: Option<&'a str>,
    /// Label and address of the one button; the address is repeated as text below.
    pub button: Option<(&'a str, &'a str)>,
    /// Label and value of a long secret to copy.
    pub paste: Option<(&'a str, &'a str)>,
    pub entries: &'a [Entry],
    pub note: &'a str,
    pub footer: &'a str,
}

const SANS: &str = "-apple-system,BlinkMacSystemFont,'Segoe UI',Roboto,Helvetica,Arial,sans-serif";
const MONO: &str = "ui-monospace,SFMono-Regular,Menlo,Consolas,monospace";
const DARK: &str = "@media (prefers-color-scheme:dark){\
.bg{background:#0f1012!important}.panel{background:#17181b!important;border-color:#2a2c32!important}\
.ink{color:#f1f2f4!important}.soft{color:#a6abb5!important}\
.well{background:#222429!important;color:#f1f2f4!important}.link{color:#a3a7f2!important}\
.rule{border-color:#2a2c32!important}}\
@media (max-width:480px){.panel{padding:28px 22px!important}.code{font-size:30px!important}}";

fn escape(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '&' => "&amp;".to_string(),
            '<' => "&lt;".to_string(),
            '>' => "&gt;".to_string(),
            '"' => "&quot;".to_string(),
            '\'' => "&#39;".to_string(),
            c => c.to_string(),
        })
        .collect()
}

fn paragraph(text: &str, size: u8, margin: &str) -> String {
    if text.is_empty() {
        return String::new();
    }
    format!(
        "<p class=\"soft\" style=\"margin:{margin};font-size:{size}px;line-height:1.55;\
         color:#515763\">{}</p>",
        escape(text)
    )
}

pub fn render(l: &Layout) -> String {
    let code = l.code.map_or(String::new(), |c| {
        format!(
            "<div class=\"well code\" style=\"margin:0 0 22px;padding:22px 8px;border-radius:14px;\
             background:#f0f1f8;text-align:center;font-family:{MONO};font-size:36px;\
             line-height:44px;font-weight:700;letter-spacing:6px;color:#16171a;\
             user-select:all\">{}</div>",
            escape(c)
        )
    });
    let button = l.button.map_or(String::new(), |(label, url)| {
        format!(
            "<table role=\"presentation\" width=\"100%\" cellpadding=\"0\" \
             cellspacing=\"0\"><tr><td align=\"center\" bgcolor=\"#5459d4\" \
             style=\"border-radius:12px\"><a href=\"{url}\" style=\"display:block;\
             padding:15px 22px;font-size:16px;line-height:20px;font-weight:600;color:#ffffff;\
             text-decoration:none;border-radius:12px\">{label}</a></td></tr></table>",
            url = escape(url),
            label = escape(label),
        )
    });
    let paste = l.paste.map_or(String::new(), |(label, value)| {
        format!(
            "{}<div class=\"well\" style=\"margin:8px 0 0;padding:12px;border-radius:8px;\
             background:#f0f1f6;font-family:{MONO};font-size:12px;line-height:18px;\
             word-break:break-all;color:#16171a\">{}</div>",
            paragraph(label, 13, "24px 0 0"),
            escape(value)
        )
    });
    let entries: String = l
        .entries
        .iter()
        .map(|e| {
            format!(
                "<p class=\"rule\" style=\"margin:0;padding:12px 0;border-top:1px solid #e4e6ea;\
                 font-size:14px;line-height:20px\"><a class=\"link\" href=\"{url}\" \
                 style=\"color:#4348bd;font-weight:600;text-decoration:none\">{title}</a><br>\
                 <span class=\"soft\" style=\"color:#515763\">{detail}</span></p>",
                url = escape(&e.url),
                title = escape(&e.title),
                detail = escape(&e.detail),
            )
        })
        .collect();
    let fallback = l.button.map_or(String::new(), |(_, url)| {
        let url = escape(url);
        let words = escape(l.fallback);
        format!(
            "<p class=\"soft rule\" style=\"margin:24px 0 0;padding-top:20px;\
             border-top:1px solid #e4e6ea;font-size:12px;line-height:18px;color:#515763\">\
             {words}<br><a class=\"link\" href=\"{url}\" \
             style=\"color:#4348bd;word-break:break-all\">{url}</a></p>"
        )
    });
    format!(
        "<!doctype html><html lang=\"{lang}\"><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
         <meta name=\"color-scheme\" content=\"light dark\">\
         <meta name=\"supported-color-schemes\" content=\"light dark\">\
         <title>{title}</title><style>{DARK}</style></head>\
         <body class=\"bg\" style=\"margin:0;padding:0;background:#f3f4f6;font-family:{SANS}\">\
         <div style=\"display:none;max-height:0;overflow:hidden;opacity:0\">{preview}</div>\
         <table role=\"presentation\" class=\"bg\" width=\"100%\" cellpadding=\"0\" \
         cellspacing=\"0\" style=\"background:#f3f4f6;font-family:{SANS}\"><tr>\
         <td align=\"center\" style=\"padding:32px 16px\">\
         <table role=\"presentation\" width=\"100%\" cellpadding=\"0\" cellspacing=\"0\" \
         style=\"max-width:480px;text-align:left\">\
         <tr><td class=\"ink\" style=\"padding:0 4px 18px;font-size:17px;font-weight:600;\
         color:#16171a\"><img src=\"{icon}\" width=\"40\" height=\"40\" alt=\"\" \
         style=\"display:inline-block;margin-right:11px;vertical-align:middle;border:0;\
         border-radius:9px\"><span style=\"vertical-align:middle\">Tracklet</span></td></tr>\
         <tr><td class=\"panel\" style=\"padding:36px;background:#ffffff;border:1px solid #e4e6ea;\
         border-radius:18px\">\
         <h1 class=\"ink\" style=\"margin:0 0 10px;font-size:22px;line-height:30px;\
         font-weight:600;color:#16171a\">{title}</h1>\
         {intro}{entries}{code}{button}{paste}{note}{fallback}</td></tr>\
         <tr><td class=\"soft\" style=\"padding:16px 4px 0;font-size:12px;line-height:18px;\
         color:#5b616d\">{footer}</td></tr>\
         </table></td></tr></table></body></html>",
        lang = escape(l.lang),
        icon = escape(l.icon),
        title = escape(l.title),
        preview = escape(l.preview),
        intro = paragraph(l.intro, 15, "0 0 22px"),
        note = paragraph(l.note, 13, "22px 0 0"),
        footer = escape(l.footer),
    )
}
