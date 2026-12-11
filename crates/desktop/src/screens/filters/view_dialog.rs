//! "Save as view" / "Edit view" dialog: name, scope (personal / team / workspace), duplicate, delete.
//! Owns: `open_save_view_dialog`, `submit_view_dialog`, `render_view_dialog`.
//! Reuses the shared project dialog chrome and the `proj.name` input; the dialog is `Dlg::SaveView`.
use super::*;
use crate::i18n;
use crate::screens::projects::Dlg;

impl Tracklet {
    /// Open the dialog: `None` saves the current filter as a new view, `Some(id)` edits a view.
    pub(crate) fn open_save_view_dialog(&mut self, id: Option<Uuid>, cx: &mut Context<Self>) {
        let (mut name, mut scope) = (String::new(), ViewScope::Personal);
        match id {
            Some(id) => {
                if let Some((n, shared, team)) = self.sync.read(|c| {
                    c.pool.get(ModelKind::View, id).map(|r| {
                        (
                            r.str("name").to_string(),
                            matches!(r.get("shared"), Some(Value::Bool(true))),
                            r.id_field("team_id"),
                        )
                    })
                }) {
                    name = n;
                    scope = ViewScope::of(shared, team);
                }
            }
            None => {
                // Suggest the filter's own description as the name.
                name = self.filter.describe(&self.lookup).join(", ");
                name.truncate(name.char_indices().nth(60).map_or(name.len(), |(i, _)| i));
            }
        }
        self.set_dialog_hints(i18n::t(i18n::MAC_LISTS_VIEW_NAME), "", cx);
        self.proj.v_scope = scope;
        self.proj.error = None;
        self.proj.menu = None;
        self.proj.dlg = Some(Dlg::SaveView(id));
        self.proj.focus_pending = true;
        self.proj.name.update(cx, |i, cx| i.set_text(&name, cx));
        cx.notify();
    }

    /// Save (create or update) from the dialog.
    pub(crate) fn submit_view_dialog(&mut self, id: Option<Uuid>, cx: &mut Context<Self>) {
        let name = self.proj.name.read(cx).text().trim().to_string();
        if name.is_empty() {
            self.proj.error = Some(i18n::t(i18n::MAC_LISTS_NAME_IS_REQUIRED).into());
            cx.notify();
            return;
        }
        let scope = self.proj.v_scope;
        match id {
            Some(id) => self.update_saved_view(id, name.clone(), scope, cx),
            None => {
                if let Some(nid) = self.save_view_as(name.clone(), scope, cx) {
                    // The new view starts out equal to the filters, so the filter bar resets.
                    self.filter = Filter::default();
                    self.rebuild_query(cx);
                    self.nav.dirty = true;
                    // Created from the views page: open it so its filters can be added.
                    if matches!(self.view, View::Views | View::TeamViews(_)) {
                        self.nav.pending_view = Some(View::Saved(nid));
                    }
                }
            }
        }
        self.proj.dlg = None;
        self.toasts.push((
            if id.is_some() {
                i18n::fill(i18n::t(i18n::MAC_LISTS_SAVED_NAME), "name", &name)
            } else {
                i18n::fill(i18n::t(i18n::MAC_LISTS_VIEW_CREATED), "name", &name)
            },
            web_time::Instant::now(),
        ));
        cx.notify();
    }

    pub(crate) fn render_view_dialog(
        &mut self,
        id: Option<Uuid>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let err = self.proj.error.clone();
        let empty = self.proj.name.read(cx).text().trim().is_empty();
        let scope = self.proj.v_scope;
        let mut bar = segmented_bar("seg-view-scope", cx);
        for (i, s) in [ViewScope::Personal, ViewScope::Team, ViewScope::Workspace]
            .into_iter()
            .enumerate()
        {
            bar = bar.child(segment(("vscope", i), s.label(), scope == s, cx).on_click(
                cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.proj.v_scope = s;
                    cx.notify();
                }),
            ));
        }
        let hint = match scope {
            ViewScope::Personal => i18n::t(i18n::MAC_LISTS_VIEW_PERSONAL),
            ViewScope::Team => i18n::t(i18n::MAC_LISTS_VIEW_TEAM),
            ViewScope::Workspace => i18n::t(i18n::MAC_LISTS_VIEW_WORKSPACE),
        };
        let summary: String = match id {
            Some(vid) => self
                .lookup
                .views
                .iter()
                .find(|v| v.0 == vid)
                .map(|v| Filter::from_json(&v.2).describe(&self.lookup).join("  ·  "))
                .unwrap_or_default(),
            None => self.filter.describe(&self.lookup).join("  ·  "),
        };
        let left = id.map(|vid| {
            div()
                .flex()
                .gap(px(4.))
                .child(
                    button(
                        "vdlg-dup",
                        i18n::t(i18n::MAC_LISTS_DUPLICATE),
                        BtnKind::Ghost,
                        false,
                        cx,
                    )
                    .on_click(cx.listener(
                        move |this, _: &ClickEvent, _, cx| {
                            this.proj.dlg = None;
                            this.duplicate_view(vid, cx);
                        },
                    )),
                )
                .child(
                    button(
                        "vdlg-del",
                        i18n::t(i18n::MAC_LISTS_DELETE),
                        BtnKind::Ghost,
                        false,
                        cx,
                    )
                    .text_color(t.colors.danger)
                    .on_click(cx.listener(
                        move |this, _: &ClickEvent, window, cx| {
                            this.proj.dlg = None;
                            this.delete_saved_view(vid, cx);
                            if this.view == View::Saved(vid) {
                                this.set_view(View::Views, window, cx);
                            }
                        },
                    )),
                )
                .into_any_element()
        });
        dialog_card(
            480.,
            if id.is_some() {
                i18n::t(i18n::MAC_LISTS_EDIT_VIEW)
            } else {
                i18n::t(i18n::MAC_LISTS_SAVE_AS_VIEW)
            },
            self.dlg_close_button(cx),
            cx,
        )
        .child(
            div()
                .p(px(20.))
                .pt(px(6.))
                .child(self.dlg_label(i18n::t(i18n::MAC_LISTS_NAME), cx))
                .child(text_field(
                    "view-name",
                    self.proj.focused[0],
                    &self.proj.name,
                    None,
                    None,
                    FieldState {
                        error: err.is_some() && empty,
                        disabled: false,
                    },
                    None,
                    cx,
                ))
                .child(self.dlg_label(i18n::t(i18n::MAC_LISTS_VISIBLE_TO), cx))
                .child(bar)
                .child(
                    div()
                        .mt(px(6.))
                        .text_size(t.text.small)
                        .text_color(t.colors.text_tertiary)
                        .child(hint),
                )
                .child(self.dlg_label(i18n::t(i18n::MAC_LISTS_FILTERS), cx))
                .child(
                    div()
                        .text_size(t.text.small)
                        .text_color(t.colors.text_secondary)
                        .child(if summary.is_empty() {
                            i18n::t(i18n::MAC_LISTS_NO_FILTERS).to_string()
                        } else {
                            summary
                        }),
                )
                .children(err.map(|e| field_error(e, cx)))
                .child(self.dlg_footer(
                    left,
                    if id.is_some() {
                        i18n::t(i18n::MAC_LISTS_SAVE)
                    } else {
                        i18n::t(i18n::MAC_LISTS_CREATE_VIEW)
                    },
                    BtnKind::Primary,
                    empty,
                    cx,
                )),
        )
        .into_any_element()
    }
}
