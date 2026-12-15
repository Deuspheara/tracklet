//! Workflow-state editor (add / rename / reorder / recolour / delete). Order is the fractional `position` key; each change is one optimistic op.
//!
//! Owns: `state_row_view`, `state_dialog`, `state_save`, `state_move`, `state_delete`.
//! Entry points: `team_detail` renders the rows.
//! Depends on: `Tracklet::mutate`.
use super::*;
use crate::i18n;
use ui::HoverRowExt as _;

impl Tracklet {
    /// State row view.
    pub(crate) fn render_state_row(
        &self,
        s: &StateInfo,
        i: usize,
        n: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let sid = s.id;
        let tid = s.team;
        let group: SharedString = format!("srow-{}", sid.as_u128() as usize).into();
        let usage = self.count_state_usage(sid);
        let icon_btn_ =
            |id: &'static str, name: &'static str, label: &'static str, enabled: bool| {
                ui::Button::new(eid(id, sid))
                    .accessibility_label(label)
                    .disabled(!enabled)
                    .line_height(gpui::phi())
                    .size(px(24.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(t.radii.md)
                    .when(enabled, |d| {
                        d.cursor_pointer()
                            .hover_bg(t.colors.control_active, t.radii.md)
                    })
                    .when(!enabled, |d| d.opacity(0.4))
                    .focus_visible(|s| s.border_1().border_color(t.colors.border_focus))
                    .child(icon(name, 14., t.colors.text_secondary))
            };
        let actions = div()
            .flex()
            .items_center()
            .gap(px(2.))
            .opacity(0.)
            .group_hover(group.clone(), |s| s.opacity(1.))
            .child(
                icon_btn_(
                    "state-up",
                    "arrow-up",
                    i18n::t(i18n::MAC_SETTINGS_MOVE_UP),
                    i > 0,
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.move_workflow_state(tid, sid, -1, cx)
                })),
            )
            .child(
                icon_btn_(
                    "state-down",
                    "arrow-down",
                    i18n::t(i18n::MAC_SETTINGS_MOVE_DOWN),
                    i + 1 < n,
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.move_workflow_state(tid, sid, 1, cx)
                })),
            )
            .child(
                icon_btn_(
                    "state-edit",
                    "square-pen",
                    i18n::t(i18n::MAC_SETTINGS_EDIT_STATUS),
                    true,
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.open_state_dialog(tid, Some(sid), window, cx)
                })),
            )
            .child(
                icon_btn_(
                    "state-del",
                    "trash-2",
                    i18n::t(i18n::MAC_SETTINGS_DELETE_STATUS),
                    true,
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.settings.dialog = Some(Dialog::Confirm(Confirm::DeleteState(sid)));
                    cx.notify();
                })),
            );
        div()
            .group(group)
            .id(eid("state-row", sid))
            .h(px(44.))
            .px(px(12.))
            .flex()
            .items_center()
            .gap(px(10.))
            .hover_row(cx)
            .child(status_icon(s.kind, s.color, 14.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_baseline()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(t.text.body)
                            .font_weight(FontWeight(500.))
                            .child(s.name.clone()),
                    )
                    .child(
                        div()
                            .text_size(t.text.small)
                            .text_color(t.colors.text_tertiary)
                            .child(crate::data::kind_label(s.kind)),
                    ),
            )
            .child(actions)
            .child(
                div()
                    .w(px(64.))
                    .text_right()
                    .text_size(t.text.small)
                    .text_color(t.colors.text_tertiary)
                    .child(i18n::counted(
                        usage,
                        i18n::MAC_SETTINGS_USAGE_ONE,
                        i18n::MAC_SETTINGS_USAGE_OTHER,
                    )),
            )
            .into_any_element()
    }

    /// Open state dialog.
    pub fn open_state_dialog(
        &mut self,
        team: Uuid,
        id: Option<Uuid>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (name, kind, color) = match id.and_then(|i| self.lookup.states.get(&i)) {
            Some(s) => (s.name.clone(), s.kind, hex_of(s.color)),
            None => (String::new(), STATE_STARTED, hex_string(COLOR_CHOICES[2])),
        };
        self.settings
            .name
            .input
            .update(cx, |i, cx| i.set_text(&name, cx));
        self.settings.error = None;
        self.settings.dialog = Some(Dialog::State {
            team,
            id,
            kind,
            color,
        });
        focus_input(&self.settings.name.input.clone(), window, cx);
        cx.notify();
    }

    /// State dialog.
    pub(crate) fn render_state_dialog(
        &mut self,
        team: Uuid,
        id: Option<Uuid>,
        kind: i64,
        color: String,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let err = self.settings.error.clone();
        let c2 = color.clone();
        let grid = self.render_color_grid(
            &color,
            move |this, hex, cx| {
                this.settings.dialog = Some(Dialog::State {
                    team,
                    id,
                    kind,
                    color: hex,
                });
                cx.notify();
            },
            cx,
        );
        let c3 = color.clone();
        let seg = segmented_bar("seg-state-kind", cx).children(KINDS.map(|(label, k)| {
            let c = c2.clone();
            segment(
                ("state-kind", k as usize),
                state_kind_label(label, k),
                kind == k,
                cx,
            )
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.settings.dialog = Some(Dialog::State {
                    team,
                    id,
                    kind: k,
                    color: c.clone(),
                });
                cx.notify();
            }))
        }));
        let empty = self.settings.name.input.read(cx).text().trim().is_empty();
        let label = |s: &'static str| {
            div()
                .mt(px(16.))
                .mb(px(8.))
                .text_size(t.text.body)
                .font_weight(FontWeight(500.))
                .child(s)
        };
        dialog_card(
            480.,
            if id.is_some() {
                i18n::t(i18n::MAC_SETTINGS_EDIT_STATUS)
            } else {
                i18n::t(i18n::MAC_SETTINGS_NEW_STATUS)
            },
            self.render_dialog_close_button(cx),
            cx,
        )
        .child(
            div()
                .p(px(20.))
                .child(
                    div()
                        .mb(px(8.))
                        .text_size(t.text.body)
                        .font_weight(FontWeight(500.))
                        .child(i18n::t(i18n::MAC_SETTINGS_NAME)),
                )
                .child(text_field(
                    "state-name",
                    self.settings.name.focused,
                    &self.settings.name.input,
                    None,
                    Some(status_icon(kind, parse_hex(&c3), 14.)),
                    FieldState {
                        error: err.is_some(),
                        disabled: false,
                    },
                    None,
                    cx,
                ))
                .children(err.map(|e| field_error(e, cx)))
                .child(label(i18n::t(i18n::MAC_SETTINGS_TYPE)))
                .child(seg)
                .child(label(i18n::t(i18n::MAC_SETTINGS_COLOUR)))
                .child(grid)
                .child(self.render_dialog_footer(
                    None,
                    if id.is_some() {
                        i18n::t(i18n::MAC_SETTINGS_SAVE)
                    } else {
                        i18n::t(i18n::MAC_SETTINGS_ADD_STATUS)
                    },
                    BtnKind::Primary,
                    empty,
                    cx,
                )),
        )
        .into_any_element()
    }

    /// State save.
    pub(crate) fn save_workflow_state(
        &mut self,
        team: Uuid,
        id: Option<Uuid>,
        kind: i64,
        color: String,
        cx: &mut Context<Self>,
    ) {
        let name = self.settings.name.input.read(cx).text().trim().to_string();
        if name.is_empty() {
            self.settings.error = Some(i18n::t(i18n::MAC_SETTINGS_NAME_IS_REQUIRED).into());
            cx.notify();
            return;
        }
        let l = self.lookup.clone();
        let siblings: Vec<&StateInfo> = l
            .states_by_team
            .get(&team)
            .into_iter()
            .flatten()
            .filter_map(|s| l.states.get(s))
            .collect();
        if siblings
            .iter()
            .any(|s| Some(s.id) != id && s.name.eq_ignore_ascii_case(&name))
        {
            self.settings.error =
                Some(i18n::t(i18n::MAC_SETTINGS_THIS_TEAM_ALREADY_HAS_ASTATUS).into());
            cx.notify();
            return;
        }
        let mut f = Fields::new();
        f.insert("name".into(), Value::Str(name));
        f.insert("kind".into(), Value::Int(kind));
        f.insert("color".into(), Value::Str(color));
        match id {
            Some(id) => self.mutate(
                vec![Op::Update {
                    model: ModelKind::WorkflowState,
                    id,
                    fields: f,
                }],
                cx,
            ),
            None => {
                let nid = self.sync.with_core(|c| c.new_id());
                let last = siblings.last().map(|s| s.position.clone());
                let pos = fracindex::between(last.as_deref(), None);
                f.insert("id".into(), Value::Id(nid));
                f.insert("team_id".into(), Value::Id(team));
                f.insert("position".into(), Value::Str(pos));
                self.mutate(
                    vec![Op::Insert {
                        model: ModelKind::WorkflowState,
                        id: nid,
                        fields: f,
                    }],
                    cx,
                );
            }
        }
        self.settings.dialog = None;
        cx.notify();
    }

    /// Move a state one slot up (-1) or down (+1) by writing a fresh key between its new neighbours.
    pub(crate) fn move_workflow_state(
        &mut self,
        team: Uuid,
        state: Uuid,
        dir: i64,
        cx: &mut Context<Self>,
    ) {
        let l = self.lookup.clone();
        let Some(ids) = l.states_by_team.get(&team) else {
            return;
        };
        let Some(i) = ids.iter().position(|s| *s == state) else {
            return;
        };
        let pos = |j: usize| l.states.get(&ids[j]).map(|s| s.position.as_str());
        let new = if dir < 0 && i > 0 {
            fracindex::between(if i >= 2 { pos(i - 2) } else { None }, pos(i - 1))
        } else if dir > 0 && i + 1 < ids.len() {
            fracindex::between(
                pos(i + 1),
                if i + 2 < ids.len() { pos(i + 2) } else { None },
            )
        } else {
            return;
        };
        let mut f = Fields::new();
        f.insert("position".into(), Value::Str(new));
        self.mutate(
            vec![Op::Update {
                model: ModelKind::WorkflowState,
                id: state,
                fields: f,
            }],
            cx,
        );
    }

    /// State delete.
    pub(crate) fn delete_workflow_state(&mut self, state: Uuid, cx: &mut Context<Self>) {
        let l = self.lookup.clone();
        let only = l
            .states
            .get(&state)
            .and_then(|s| l.states_by_team.get(&s.team))
            .is_some_and(|v| v.len() <= 1);
        if only || self.count_state_usage(state) > 0 {
            return;
        }
        self.mutate(
            vec![Op::Delete {
                model: ModelKind::WorkflowState,
                id: state,
            }],
            cx,
        );
        self.settings_toast(i18n::t(i18n::MAC_SETTINGS_STATUS_DELETED));
    }
}
