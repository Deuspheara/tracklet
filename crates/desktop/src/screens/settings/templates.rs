//! Issue templates page: the workspace's templates and each team's, to write, use, duplicate
//! and delete. The editor is the create modal (`app/actions/templates.rs`).
//!
//! Owns: `Tracklet::render_templates_page`.
//! Entry points: `templates_page` (dispatched from `settings/mod.rs`).
//! Depends on: `widgets`, `data::template_summary`.
use super::*;
use crate::data::template_summary;
use crate::i18n;
use model::IssueTemplate;
use ui::FocusExt as _;
use ui::HoverRowExt as _;

impl Tracklet {
    /// Templates page.
    pub(crate) fn render_templates_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let all = self.templates_for(None, false);
        let toolbar = div()
            .mt(px(16.))
            .flex()
            .items_center()
            .gap(px(12.))
            .child(
                div()
                    .flex_1()
                    .text_size(t.text.body)
                    .text_color(t.colors.text_meta)
                    .child(
                        "Start issues from a saved title, description and properties: \
                         pick a template in the new issue dialog (⇧⌘T) or press ⌥C.",
                    ),
            )
            .child(
                button(
                    "template-new",
                    i18n::t(i18n::MAC_SETTINGS_NEW_TEMPLATE),
                    BtnKind::Primary,
                    false,
                    cx,
                )
                .when(ui::probes_enabled(), |d| {
                    d.child(ui::probe("template-new".to_string()))
                })
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.open_template_editor(None, None, window, cx)
                })),
            );
        let mut body = div().child(toolbar);
        if all.is_empty() {
            body = body.child(
                div()
                    .mt(px(48.))
                    .text_size(t.text.body)
                    .text_color(t.colors.text_tertiary)
                    .child(i18n::t(i18n::MAC_SETTINGS_NO_TEMPLATES_YET_ABUG_REPORT)),
            );
        }
        let teams = self
            .lookup
            .teams
            .iter()
            .map(|t| (Some(t.id), t.name.clone()));
        let scopes: Vec<(Option<Uuid>, String)> =
            std::iter::once((None, i18n::t(i18n::MAC_SETTINGS_WORKSPACE).to_string()))
                .chain(teams)
                .collect();
        let mut at = 0;
        for (scope, name) in scopes {
            let rows: Vec<AnyElement> = all
                .iter()
                .filter(|x| x.team_id == scope)
                .map(|x| {
                    at += 1;
                    self.render_template_row(x, at - 1, cx)
                })
                .collect();
            if rows.is_empty() {
                continue;
            }
            body = body
                .child(section_head(&name, None, cx))
                .child(card(rows, cx));
        }
        self.render_settings_frame(
            i18n::t(i18n::MAC_SETTINGS_TEMPLATES),
            true,
            body.into_any_element(),
            cx,
        )
    }

    /// One template: click or Enter edits it, the buttons use it or open its menu.
    fn render_template_row(
        &mut self,
        template: &IssueTemplate,
        at: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let id = template.id;
        let team = template.team_id;
        let open = self.settings.menu == Some(Menu::Template(id));
        let anchor = format!("template-more-{id}");
        let summary = template_summary(template);
        let menu = open.then(|| {
            let items = vec![
                settings_menu_item(
                    "template-edit",
                    i18n::t(i18n::MAC_SETTINGS_EDIT_TEMPLATE),
                    false,
                    None,
                    cx,
                    move |this, window, cx| this.open_template_editor(Some(id), team, window, cx),
                ),
                settings_menu_item(
                    "template-duplicate",
                    i18n::t(i18n::MAC_SETTINGS_DUPLICATE),
                    false,
                    None,
                    cx,
                    move |this, _, cx| {
                        this.duplicate_template(id, cx);
                    },
                ),
                settings_menu_item(
                    "template-delete",
                    i18n::t(i18n::MAC_SETTINGS_DELETE_TEMPLATE),
                    true,
                    None,
                    cx,
                    move |this, window, cx| {
                        // The row and its menu button go away: shortcuts (⌘Z) stay with the page.
                        window.focus(&this.focus, cx);
                        this.delete_template(id, cx)
                    },
                ),
            ];
            settings_menu(
                i18n::t(i18n::MAC_SETTINGS_TEMPLATE_ACTIONS),
                &anchor,
                200.,
                true,
                items,
                cx,
            )
        });
        let more = div()
            .id(eid("template-more", id))
            .pressable(i18n::t(i18n::MAC_SETTINGS_TEMPLATE_ACTIONS))
            .size(px(24.))
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .cursor_pointer()
            .hover_bg(t.colors.control_active, t.radii.pill)
            .tab_stop_ring_rounded(t.radii.pill, cx)
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                this.settings.menu =
                    (this.settings.menu != Some(Menu::Template(id))).then_some(Menu::Template(id));
                cx.notify();
            }))
            .child(ui::trigger_bounds(anchor.clone()))
            .when(ui::probes_enabled(), |d| {
                d.child(ui::probe(format!("template-more-{at}")))
            })
            .child(icon("ellipsis", 16., t.colors.text_secondary));
        let create = button(
            eid("template-use", id),
            i18n::t(i18n::MAC_SETTINGS_USE),
            BtnKind::Ghost,
            false,
            cx,
        )
        .when(ui::probes_enabled(), |d| {
            d.child(ui::probe(format!("template-use-{at}")))
        })
        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
            cx.stop_propagation();
            this.open_create_from_template(id, window, cx)
        }));
        div()
            .id(eid("template-row", id))
            .pressable(i18n::fill(
                i18n::t(i18n::MAC_SETTINGS_TEMPLATE_NAMED),
                "name",
                &template.name,
            ))
            .min_h(px(56.))
            .px(px(12.))
            .py(px(8.))
            .flex()
            .items_center()
            .gap(px(12.))
            .cursor_pointer()
            .hover_row(cx)
            .tab_stop_ring(cx)
            .when(ui::probes_enabled(), |d| {
                d.child(ui::probe(format!("template-row-{at}")))
            })
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.open_template_editor(Some(id), team, window, cx)
            }))
            .child(icon("file-text", 16., t.colors.text_tertiary))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        ui::truncate_with_tooltip(
                            ("template-name", at),
                            template.name.clone(),
                            t.text.body,
                        )
                        .text_size(t.text.body)
                        .font_weight(FontWeight(500.))
                        .text_color(t.colors.text),
                    )
                    .when(!summary.is_empty(), |d| {
                        d.child(
                            ui::truncate_with_tooltip(
                                ("template-summary", at),
                                summary,
                                t.text.small,
                            )
                            .text_size(t.text.small)
                            .text_color(t.colors.text_meta),
                        )
                    }),
            )
            .child(create)
            .child(more)
            .children(menu.flatten())
            .into_any_element()
    }
}
