//! Pulse: every project and initiative update in one feed, newest first, under its day.
//!
//! Owns: `render_pulse`. Entry points: `View::Pulse` (More menu, command menu).
//! Depends on: `data::pulse`.
use super::*;
use crate::data::{PulseItem, PulseSource, health_from_i64, pulse_items};
use crate::i18n;
use crate::screens::dashboards::PulseTab;
use crate::screens::empty_states::{Art, empty_block};

const DAY_MS: i64 = 86_400_000;

/// The heading of a day.
fn day_name(day: i64, today: i64) -> String {
    match today - day {
        0 => i18n::t(i18n::MAC_PAGES_TODAY).into(),
        1 => i18n::t(i18n::MAC_PAGES_YESTERDAY).into(),
        _ => fmt_day(day),
    }
}

impl Tracklet {
    pub(crate) fn pulse_listed(&self) -> Vec<PulseItem> {
        let tab = self.dash.pulse;
        let mut items = self.sync.read(pulse_items);
        items.retain(|i| match tab {
            PulseTab::All => true,
            PulseTab::Projects => matches!(i.source, PulseSource::Project(_)),
            PulseTab::Initiatives => matches!(i.source, PulseSource::Initiative(_)),
        });
        items
    }

    pub(crate) fn render_pulse(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let tab = self.dash.pulse;
        let tabs: Vec<AnyElement> = PulseTab::ALL
            .into_iter()
            .map(|to| {
                tab_button(to.key(), to.label(), tab == to, cx)
                    .when(ui::probes_enabled(), |d| {
                        d.child(ui::probe(to.key().to_string()))
                    })
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.dash.pulse = to;
                        cx.notify();
                    }))
                    .into_any_element()
            })
            .collect();
        let tabs = ui::tab_row(cx).children(tabs).into_any_element();
        let top = self.render_view_bar(Some(tabs), vec![], cx);
        let items = self.pulse_listed();
        let body = if items.is_empty() {
            empty_block(
                Art::Target,
                i18n::t(i18n::MAC_PAGES_NO_UPDATES_YET),
                Some(i18n::t(i18n::MAC_PAGES_STATUS_UPDATES_POSTED_ON_PROJECTS_AND).into()),
                vec![],
                false,
                cx,
            )
        } else {
            let today = today();
            let mut out: Vec<AnyElement> = vec![];
            let mut day = None;
            for (i, item) in items.iter().enumerate() {
                let of = item.at.div_euclid(DAY_MS);
                if day != Some(of) {
                    day = Some(of);
                    out.push(
                        div()
                            .w_full()
                            .max_w(px(metrics::CONTENT_MAX))
                            .flex_none()
                            .px(px(24.))
                            .pt(px(20.))
                            .pb(px(8.))
                            .text_size(t.text.small)
                            .font_weight(FontWeight(600.))
                            .text_color(t.colors.text_tertiary)
                            .child(day_name(of, today))
                            .into_any_element(),
                    );
                }
                out.push(self.render_pulse_item(i, item, cx));
            }
            div()
                .id("pulse-feed")
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .pb(px(32.))
                .overflow_y_scroll()
                .children(out)
                .with_scrollbar()
                .into_any_element()
        };
        div()
            .id("pulse")
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .child(top)
            .child(body)
            .into_any_element()
    }

    /// One update; a click opens what it is about.
    fn render_pulse_item(
        &mut self,
        i: usize,
        item: &PulseItem,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let author = self.lookup.user_name(item.author);
        let source = item.source;
        let glyph = match source {
            PulseSource::Project(_) => "box",
            PulseSource::Initiative(_) => "target",
        };
        let card = div()
            .id(("pulse-item", i))
            .pressable(i18n::fill(
                &i18n::fill(i18n::t(i18n::MAC_PAGES_ITEM_NAME), "author", &author),
                "name",
                &item.name,
            ))
            .relative()
            .when(ui::probes_enabled(), |d| {
                d.child(ui::probe(format!("pulse-item-{i}")))
            })
            .p(px(12.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .rounded(t.radii.lg)
            .border_1()
            .border_color(t.colors.border_subtle)
            .cursor_pointer()
            .hover_bg(t.colors.row_hover, t.radii.lg)
            .on_click(
                cx.listener(move |this, _: &ClickEvent, window, cx| match source {
                    PulseSource::Project(p) => this.open_project(p, window, cx),
                    PulseSource::Initiative(id) => this.open_initiative(id, window, cx),
                }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(icon(glyph, 14., parse_hex(&item.color)))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_size(t.text.body)
                            .font_weight(FontWeight(600.))
                            .text_color(t.colors.text)
                            .child(item.name.clone()),
                    )
                    .child(health_pill(health_from_i64(item.health), cx))
                    .child(div().flex_1())
                    .child(avatar(&author, false, 16.))
                    .child(
                        div()
                            .flex_none()
                            .text_size(t.text.small)
                            .text_color(t.colors.text_tertiary)
                            .child(format!("{author} \u{b7} {}", ago(item.at))),
                    ),
            )
            .child(
                div()
                    .text_size(t.text.body)
                    .line_height(px(20.))
                    .text_color(t.colors.text_secondary)
                    .child(item.body.clone()),
            );
        div()
            .w_full()
            .max_w(px(metrics::CONTENT_MAX))
            .flex_none()
            .px(px(24.))
            .pb(px(8.))
            .child(card)
            .into_any_element()
    }
}
