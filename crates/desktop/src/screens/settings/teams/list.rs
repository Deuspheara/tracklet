//! Teams list and team detail pages (rename, key, delete).
//!
//! Owns: `teams_list`, `team_detail`, `settings_save_team`.
//! Entry points: `teams_page` dispatches here.
//! Depends on: `workflow_states`.
use super::dialogs::valid_key;
use super::*;
use crate::i18n;
use crate::screens::shared::team_badge::team_badge;

impl Tracklet {
    /// Teams list.
    pub(crate) fn render_teams_list(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let l = self.lookup.clone();
        let counts: BTreeMap<Uuid, (usize, usize)> = self.sync.read(|c| {
            let mut m: BTreeMap<Uuid, (usize, usize)> = BTreeMap::new();
            for r in c.pool.all(ModelKind::Issue) {
                if let Some(tid) = r.id_field("team_id") {
                    m.entry(tid).or_default().0 += 1;
                }
            }
            for r in c.pool.all(ModelKind::Membership) {
                if let Some(tid) = r.id_field("team_id") {
                    m.entry(tid).or_default().1 += 1;
                }
            }
            m
        });
        let head = div()
            .mt(px(16.))
            .h(px(32.))
            .flex()
            .items_center()
            .px(px(12.))
            .child(th(i18n::t(i18n::MAC_SETTINGS_NAME), cx).flex_1())
            .child(th(i18n::t(i18n::MAC_SETTINGS_KEY), cx).w(px(100.)))
            .child(th(i18n::t(i18n::MAC_SETTINGS_STATUSES), cx).w(px(100.)))
            .child(th(i18n::t(i18n::MAC_SETTINGS_MEMBERS), cx).w(px(100.)))
            .child(th(i18n::t(i18n::MAC_SETTINGS_ISSUES), cx).w(px(78.)));
        let rows = l.teams.iter().map(|tm| {
            let tid = tm.id;
            let (issues, members) = counts.get(&tid).copied().unwrap_or_default();
            table_row(eid("team-row", tid), 44., cx)
                .pressable(tm.name.clone())
                .px(px(12.))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.settings.team_sel = Some(tid);
                    this.settings_seed(cx);
                }))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .child(team_badge(tm, 20., cx))
                        .child(div().font_weight(FontWeight(500.)).child(tm.name.clone())),
                )
                .child(
                    div()
                        .w(px(100.))
                        .text_size(t.text.small)
                        .text_color(t.colors.text_secondary)
                        .child(tm.key.clone()),
                )
                .child(
                    div()
                        .w(px(100.))
                        .text_size(t.text.small)
                        .text_color(t.colors.text_secondary)
                        .child(l.states_by_team.get(&tid).map_or(0, Vec::len).to_string()),
                )
                .child(
                    div()
                        .w(px(100.))
                        .text_size(t.text.small)
                        .text_color(t.colors.text_secondary)
                        .child(members.to_string()),
                )
                .child(
                    div()
                        .w(px(78.))
                        .text_size(t.text.small)
                        .text_color(t.colors.text_secondary)
                        .child(issues.to_string()),
                )
                .child(icon("chevron-right", 14., t.colors.text_quaternary))
                .into_any_element()
        });
        let toolbar =
            div()
                .mt(px(16.))
                .h(px(32.))
                .flex()
                .items_center()
                .child(
                    div()
                        .flex_1()
                        .text_size(t.text.body)
                        .text_color(t.colors.text_tertiary)
                        .child(i18n::t(
                            i18n::MAC_SETTINGS_TEAMS_OWN_ISSUES_WORKFLOW_STATUSES_AND,
                        )),
                )
                .child(
                    button(
                        "team-new",
                        i18n::t(i18n::MAC_SETTINGS_NEW_TEAM),
                        BtnKind::Primary,
                        false,
                        cx,
                    )
                    .on_click(cx.listener(
                        |this, _: &ClickEvent, window, cx| this.open_team_dialog(window, cx),
                    )),
                );
        self.render_settings_frame(
            i18n::t(i18n::MAC_SETTINGS_TEAMS),
            false,
            div()
                .child(toolbar)
                .child(div().flex().flex_col().child(head).children(rows))
                .into_any_element(),
            cx,
        )
    }

    /// Team detail.
    pub(crate) fn render_team_detail(&mut self, tid: Uuid, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let l = self.lookup.clone();
        let tm = l.team(tid).cloned().expect("team");
        let name = self
            .settings
            .team_name
            .input
            .read(cx)
            .text()
            .trim()
            .to_string();
        let key = self
            .settings
            .team_key
            .input
            .read(cx)
            .text()
            .trim()
            .to_string();
        let dirty = (name != tm.name || key != tm.key) && !name.is_empty() && !key.is_empty();
        let key_bad = !key.is_empty() && !valid_key(&key);
        let states: Vec<StateInfo> = l
            .states_by_team
            .get(&tid)
            .map(|v| v.iter().filter_map(|s| l.states.get(s).cloned()).collect())
            .unwrap_or_default();
        let n = states.len();
        let rows: Vec<AnyElement> = states
            .iter()
            .enumerate()
            .map(|(i, s)| self.render_state_row(s, i, n, cx))
            .collect();
        let back = div()
            .id("team-back")
            .pressable(i18n::t(i18n::MAC_SETTINGS_ALL_TEAMS))
            .h(px(24.))
            .mb(px(8.))
            .flex()
            .items_center()
            .gap(px(4.))
            .cursor_pointer()
            .text_size(t.text.body)
            .text_color(t.colors.text_tertiary)
            .hover(|s| s.text_color(t.colors.text))
            .focusable()
            .focus_visible(|s| s.text_color(t.colors.text))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.settings.team_sel = None;
                cx.notify();
            }))
            .child(icon("chevron-left", 14., t.colors.text_tertiary))
            .child(i18n::t(i18n::MAC_SETTINGS_TEAMS));
        let field = |label: &'static str, f: &Field, w: f32, err: bool, cx: &mut Context<Self>| {
            div()
                .flex()
                .flex_col()
                .gap(px(6.))
                .w(px(w))
                .child(
                    div()
                        .text_size(t.text.small)
                        .font_weight(FontWeight(500.))
                        .text_color(t.colors.text_secondary)
                        .child(label),
                )
                .child(text_field(
                    label,
                    f.focused,
                    &f.input,
                    None,
                    None,
                    FieldState {
                        error: err,
                        disabled: false,
                    },
                    None,
                    cx,
                ))
        };
        let general = card(
            vec![
                div()
                    .p(px(12.))
                    .flex()
                    .items_end()
                    .gap(px(12.))
                    .child(field(
                        i18n::t(i18n::MAC_SETTINGS_NAME),
                        &self.settings.team_name,
                        340.,
                        false,
                        cx,
                    ))
                    .child(field(
                        i18n::t(i18n::MAC_SETTINGS_KEY),
                        &self.settings.team_key,
                        100.,
                        key_bad,
                        cx,
                    ))
                    .child(div().flex_1())
                    .children(dirty.then(|| {
                        button(
                            "team-save",
                            i18n::t(i18n::MAC_SETTINGS_SAVE_CHANGES),
                            BtnKind::Primary,
                            key_bad,
                            cx,
                        )
                        .on_click(
                            cx.listener(|this, _: &ClickEvent, _, cx| this.settings_save_team(cx)),
                        )
                    }))
                    .into_any_element(),
            ],
            cx,
        );
        let states_head = section_head(
            i18n::t(i18n::MAC_SETTINGS_WORKFLOW_STATUSES),
            Some(i18n::t(
                i18n::MAC_SETTINGS_STATUSES_MOVE_ISSUES_FROM_BACKLOG_TO,
            )),
            cx,
        );
        let body = div()
            .child(back)
            .child(section_head(i18n::t(i18n::MAC_SETTINGS_GENERAL), None, cx).mt(px(8.)))
            .child(general)
            .children(
                key_bad
                    .then(|| field_error(i18n::t(i18n::MAC_SETTINGS_KEYS_ARE2_TO5_LETTERS2), cx)),
            )
            .child(self.render_team_look(tid, cx))
            .child(self.render_team_members(tid, cx))
            .child(self.render_team_estimates(tid, cx))
            .child(self.render_team_cycle_auto_add(tid, cx))
            .child(self.render_team_recurring(tid, cx))
            .child(self.render_team_triage(tid, cx))
            .child(self.render_team_automations(tid, cx));
        // Inherited statuses are the parent's to change.
        let body = if tm.inherits & model::INHERIT_STATUSES != 0 {
            body
        } else {
            body.child(
                div()
                    .flex()
                    .items_end()
                    .child(div().flex_1().child(states_head))
                    .child(
                        div().mb(px(12.)).child(
                            button(
                                "state-add",
                                i18n::t(i18n::MAC_SETTINGS_ADD_STATUS),
                                BtnKind::Secondary,
                                false,
                                cx,
                            )
                            .on_click(cx.listener(
                                move |this, _: &ClickEvent, window, cx| {
                                    this.open_state_dialog(tid, None, window, cx)
                                },
                            )),
                        ),
                    ),
            )
            .child(card(rows, cx))
        };
        self.render_settings_frame(tm.name.clone(), true, body.into_any_element(), cx)
    }

    /// Settings save team.
    pub(crate) fn settings_save_team(&mut self, cx: &mut Context<Self>) {
        let Some(tid) = self.settings.team_sel else {
            return;
        };
        let name = self
            .settings
            .team_name
            .input
            .read(cx)
            .text()
            .trim()
            .to_string();
        let key = self
            .settings
            .team_key
            .input
            .read(cx)
            .text()
            .trim()
            .to_uppercase();
        if name.is_empty() || !valid_key(&key) {
            return;
        }
        if self
            .lookup
            .teams
            .iter()
            .any(|x| x.id != tid && (x.key == key || x.name.eq_ignore_ascii_case(&name)))
        {
            self.settings_toast(i18n::t(
                i18n::MAC_SETTINGS_ANOTHER_TEAM_ALREADY_USES_THIS_NAME,
            ));
            cx.notify();
            return;
        }
        let mut f = Fields::new();
        f.insert("name".into(), Value::Str(name));
        f.insert("key".into(), Value::Str(key));
        self.mutate(
            vec![Op::Update {
                model: ModelKind::Team,
                id: tid,
                fields: f,
            }],
            cx,
        );
        self.settings_toast(i18n::t(i18n::MAC_SETTINGS_TEAM_SAVED));
    }
}
