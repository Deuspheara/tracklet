//! Issue labels page: filterable tree (labels named `Group/Name` nest under `Group`).
//!
//! Owns: `labels_page`, `label_tree`, `label_usage`, `hex_of`, `ago_long`.
//! Entry points: `labels_page` (dispatched from `settings/mod.rs`).
//! Depends on: `rows`, `dialogs`, `actions`.
mod actions;
mod dialogs;
mod rows;

use super::*;
use crate::i18n;

/// Largest transaction the server accepts is 200 ops; stay well under it.
pub(crate) const CHUNK: usize = 150;

/// `LabelRow` state.
pub(crate) struct LabelRow {
    id: Option<Uuid>,
    full: String,
    short: String,
    color: Hsla,
    usage: usize,
    last: Option<i64>,
    created: i64,
    children: Vec<LabelRow>,
}

/// Creation time encoded in a v7 uuid; other ids fall back to the workspace creation time.
pub(crate) fn created_ms(id: Uuid, fallback: i64) -> i64 {
    if id.get_version_num() == 7 {
        (id.as_u128() >> 80) as i64
    } else {
        fallback
    }
}

impl Tracklet {
    /// (issues using the label, newest created_at among them).
    pub(crate) fn count_label_usage(&self, label: Uuid) -> (usize, Option<i64>) {
        self.sync.read(|c| {
            let mut n = 0;
            let mut last: Option<i64> = None;
            for r in c.pool.all(ModelKind::Issue) {
                if r.ids("label_ids").contains(&label) {
                    n += 1;
                    last = last.max(Some(r.int("created_at")));
                }
            }
            (n, last)
        })
    }

    fn label_tree(&self, q: &str) -> Vec<LabelRow> {
        let ws_created = self
            .sync
            .read(|c| {
                c.pool
                    .all(ModelKind::Workspace)
                    .map(|r| r.int("created_at"))
                    .max()
            })
            .unwrap_or(0);
        let usage: BTreeMap<Uuid, (usize, Option<i64>)> = self.sync.read(|c| {
            let mut m: BTreeMap<Uuid, (usize, Option<i64>)> = BTreeMap::new();
            for r in c.pool.all(ModelKind::Issue) {
                for l in r.ids("label_ids") {
                    let e = m.entry(*l).or_default();
                    e.0 += 1;
                    e.1 = e.1.max(Some(r.int("created_at")));
                }
            }
            m
        });
        let mk = |l: &LabelInfo, short: String| LabelRow {
            id: Some(l.id),
            full: l.name.clone(),
            short,
            color: l.color,
            usage: usage.get(&l.id).map_or(0, |u| u.0),
            last: usage.get(&l.id).and_then(|u| u.1),
            created: created_ms(l.id, ws_created),
            children: vec![],
        };
        let mut top: BTreeMap<String, LabelRow> = BTreeMap::new();
        let mut kids: Vec<(String, LabelRow)> = vec![];
        for l in self.lookup.labels.values() {
            match l.name.split_once('/') {
                Some((g, rest)) if !g.is_empty() && !rest.is_empty() => {
                    kids.push((g.to_string(), mk(l, rest.to_string())))
                }
                _ => {
                    top.insert(l.name.clone(), mk(l, l.name.clone()));
                }
            }
        }
        for (g, k) in kids {
            let e = top.entry(g.clone()).or_insert_with(|| LabelRow {
                id: None,
                full: g.clone(),
                short: g.clone(),
                color: Hsla::default(),
                usage: 0,
                last: None,
                created: k.created,
                children: vec![],
            });
            e.created = e.created.max(k.created);
            e.children.push(k);
        }
        let ql = q.to_lowercase();
        let mut out: Vec<LabelRow> = top
            .into_values()
            .filter_map(|mut r| {
                if ql.is_empty() {
                    return Some(r);
                }
                let own = r.full.to_lowercase().contains(&ql);
                r.children
                    .retain(|c| own || c.full.to_lowercase().contains(&ql));
                (own || !r.children.is_empty()).then_some(r)
            })
            .collect();
        // The column says "Name ↑": A to Z, in groups too.
        out.sort_by_cached_key(|r| (r.short.to_lowercase(), r.id));
        for r in &mut out {
            r.children
                .sort_by_cached_key(|c| (c.short.to_lowercase(), c.id));
        }
        out
    }

    /// Labels page.
    pub(crate) fn render_labels_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let q = self
            .settings
            .label_q
            .input
            .read(cx)
            .text()
            .trim()
            .to_string();
        let tree = self.label_tree(&q);
        let menu_open = self.settings.menu.clone();
        let q_empty = q.is_empty();
        let clear = (!q_empty).then(|| {
            div()
                .id("label-q-clear")
                .pressable(i18n::t(i18n::MAC_SETTINGS_CLEAR_SEARCH))
                .size(px(16.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .rounded(t.radii.sm)
                .hover_bg(t.colors.row_hover, t.radii.sm)
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.settings
                        .label_q
                        .input
                        .update(cx, |i, cx| i.set_text("", cx));
                    cx.notify();
                }))
                .child(icon("x", 14., t.colors.text_tertiary))
                .into_any_element()
        });
        let toolbar = div()
            .mt(px(14.))
            .h(px(32.))
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                text_field(
                    "label-q",
                    self.settings.label_q.focused,
                    &self.settings.label_q.input,
                    Some("search"),
                    clear,
                    FieldState::default(),
                    None,
                    cx,
                )
                .w(px(300.)),
            )
            .child(div().flex_1())
            .child(
                button(
                    "label-new-group",
                    i18n::t(i18n::MAC_SETTINGS_NEW_GROUP),
                    BtnKind::Secondary,
                    false,
                    cx,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.open_label_dialog(None, Some("Group"), window, cx)
                })),
            )
            .child(
                button(
                    "label-new",
                    i18n::t(i18n::MAC_SETTINGS_NEW_LABEL),
                    BtnKind::Primary,
                    false,
                    cx,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.open_label_dialog(None, None, window, cx)
                })),
            );
        if tree.is_empty() {
            let body = if q_empty {
                div()
                    .mt(px(48.))
                    .text_size(t.text.body)
                    .text_color(t.colors.text_tertiary)
                    .child(i18n::t(i18n::MAC_SETTINGS_NO_LABELS_YET_CREATE_ONE_TO))
                    .into_any_element()
            } else {
                self.render_settings_empty(
                    i18n::t(i18n::MAC_SETTINGS_NO_LABELS_MATCH_YOUR_SEARCH),
                    i18n::t(i18n::MAC_SETTINGS_CLEAR_FILTER),
                    cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.settings
                            .label_q
                            .input
                            .update(cx, |i, cx| i.set_text("", cx));
                        cx.notify();
                    }),
                    cx,
                )
            };
            return self.render_settings_frame(
                i18n::t(i18n::MAC_SETTINGS_ISSUE_LABELS),
                false,
                div().child(toolbar).child(body).into_any_element(),
                cx,
            );
        }
        let head = div()
            .mt(px(16.))
            .h(px(32.))
            .flex()
            .items_center()
            .child(th(format!("{} \u{2191}", i18n::t(i18n::MAC_SETTINGS_NAME)), cx).flex_1())
            .child(th(i18n::t(i18n::MAC_SETTINGS_USAGE), cx).w(px(158.)))
            .child(th(i18n::t(i18n::MAC_SETTINGS_LAST_APPLIED), cx).w(px(102.)))
            .child(th(i18n::t(i18n::MAC_SETTINGS_CREATED), cx).w(px(78.)));
        let mut rows: Vec<AnyElement> = vec![];
        for g in &tree {
            let is_group = !g.children.is_empty();
            let collapsed = is_group && self.settings.collapsed.contains(&g.full) && q_empty;
            rows.push(self.render_label_row(g, false, false, is_group, collapsed, &menu_open, cx));
            if is_group && !collapsed {
                let n = g.children.len();
                for (i, c) in g.children.iter().enumerate() {
                    rows.push(self.render_label_row(
                        c,
                        true,
                        i + 1 == n,
                        false,
                        false,
                        &menu_open,
                        cx,
                    ));
                }
            }
        }
        self.render_settings_frame(
            i18n::t(i18n::MAC_SETTINGS_ISSUE_LABELS),
            false,
            div()
                .child(toolbar)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .child(head)
                        .child(div().h(px(1.)).w_full().bg(t.colors.border_subtle))
                        .children(rows),
                )
                .into_any_element(),
            cx,
        )
    }
}

/// `MAX_NAME_LEN` constant.
pub(crate) const MAX_NAME_LEN: usize = 120;

/// Hex of.
pub(crate) fn hex_of(c: Hsla) -> String {
    let rgb = c.to_rgb();
    format!(
        "#{:02x}{:02x}{:02x}",
        (rgb.r * 255.).round() as u8,
        (rgb.g * 255.).round() as u8,
        (rgb.b * 255.).round() as u8
    )
}

/// "3 hours ago" style relative time for the Last applied column.
pub(crate) fn ago_long(ms: i64) -> String {
    let d = (display_now_ms() - ms).max(0) / 1000;
    let (n, one, other) = match d {
        0..=59 => return i18n::t(i18n::MAC_SETTINGS_JUST_NOW).into(),
        60..=3599 => (
            d / 60,
            i18n::MAC_SETTINGS_USED_MINUTE_ONE,
            i18n::MAC_SETTINGS_USED_MINUTE_OTHER,
        ),
        3600..=86_399 => (
            d / 3600,
            i18n::MAC_SETTINGS_USED_HOUR_ONE,
            i18n::MAC_SETTINGS_USED_HOUR_OTHER,
        ),
        86_400..=2_591_999 => (
            d / 86_400,
            i18n::MAC_SETTINGS_USED_DAY_ONE,
            i18n::MAC_SETTINGS_USED_DAY_OTHER,
        ),
        _ => (
            d / 2_592_000,
            i18n::MAC_SETTINGS_USED_MONTH_ONE,
            i18n::MAC_SETTINGS_USED_MONTH_OTHER,
        ),
    };
    i18n::counted(n as usize, one, other)
}
