//! Projects list mode: the small section button, the list and its rows.
//! Owns: `phdr_btn`, `project_glyph`, `render_projects_list`, `render_project_list_row`.
//! Depends on: `state`, `rows`.
use super::*;
use crate::i18n;
use ui::HoverRowExt as _;

// Widths of the list's columns, shared by their names and the rows.
const NAME_W: f32 = 280.;
const HEALTH_W: f32 = 92.;
const PRIORITY_W: f32 = 48.;
const LEAD_W: f32 = 36.;
const TARGET_W: f32 = 64.;
const PROGRESS_W: f32 = 96.;
const STATUS_W: f32 = 110.;

/// The line naming the columns, above the first group.
fn column_names(cx: &App) -> AnyElement {
    let t = theme(cx);
    let name =
        |label: &'static str, w: f32| div().w(px(w)).flex_none().whitespace_nowrap().child(label);
    div()
        .h(px(30.))
        .flex_none()
        .pl(px(24.))
        .pr(px(20.))
        .flex()
        .items_center()
        .gap(px(12.))
        .text_size(t.text.small)
        .text_color(t.colors.text_tertiary)
        .child(name(i18n::t(i18n::MAC_PROJECTS_NAME), NAME_W))
        .child(name(i18n::t(i18n::MAC_PROJECTS_HEALTH), HEALTH_W))
        .child(name(i18n::t(i18n::MAC_PROJECTS_PRIORITY), PRIORITY_W))
        .child(name(i18n::t(i18n::MAC_PROJECTS_LEAD_COLUMN), LEAD_W))
        .child(div().flex_1().min_w_0())
        .child(name(i18n::t(i18n::MAC_PROJECTS_TARGET_COLUMN), TARGET_W))
        .child(name(i18n::t(i18n::MAC_PROJECTS_PROGRESS), PROGRESS_W))
        .child(name(i18n::t(i18n::MAC_PROJECTS_STATUS), STATUS_W))
        .into_any_element()
}

impl Tracklet {
    // ------------------------------------------------------------------ small shared parts
    /// Plain bordered 24 px text button of a section heading (`Add projects`, `Post update`).
    pub(crate) fn phdr_btn(
        &self,
        id: &'static str,
        label: &str,
        lead: Option<&'static str>,
        chev: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let t = theme(cx);
        div()
            .id(id)
            .pressable(label.to_string())
            .h(px(26.))
            .px(px(8.))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(5.))
            .rounded_full()
            .border_1()
            .border_color(t.colors.border_panel)
            .bg(t.colors.control)
            .text_size(t.text.small)
            .font_weight(FontWeight(450.))
            .text_color(t.colors.text_secondary)
            .cursor_pointer()
            .hover(|d| d.text_color(t.colors.text))
            .hover_bg(t.colors.control_hover, px(13.))
            .child(ui::trigger_bounds(id))
            .children(lead.map(|n| icon(n, 14., t.colors.text_meta)))
            .child(label.to_string())
            .when(chev, |d| {
                d.child(icon("chevron-down", 12., t.colors.text_meta))
            })
    }

    fn status_chip(&self, state: i64, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let (name, kind) = pstatus(state);
        div()
            .flex()
            .items_center()
            .gap(px(6.))
            .text_size(t.text.small)
            .text_color(t.colors.text_secondary)
            .child(status_icon(kind, t.status_color(kind), 14.))
            .child(name)
            .into_any_element()
    }

    /// A project's symbol tile, in the hue of the project colour.
    pub(crate) fn project_glyph(&self, icon_name: &str, color: Hsla, size: f32) -> AnyElement {
        ui::project_tile(icon_name, color.h, size).into_any_element()
    }

    fn heading_parts(&self, heading: Heading, cx: &mut Context<Self>) -> (AnyElement, String) {
        let t = theme(cx);
        match heading {
            Heading::Status(st) => {
                let (name, kind) = pstatus(st);
                (status_icon(kind, t.status_color(kind), 14.), name.into())
            }
            Heading::Priority(p) => (priority_icon(p, cx), priority_name(p).into()),
            Heading::Label(id) => match id.and_then(|id| self.lookup.labels.get(&id)) {
                Some(l) => (label_dot(l.color), l.name.clone()),
                None => (
                    label_dot(t.colors.text_quaternary),
                    i18n::t(i18n::MAC_PROJECTS_NO_LABEL).into(),
                ),
            },
        }
    }

    /// The first labels of a project as chips, then how many more there are.
    fn project_label_chips(&self, ids: &[Uuid], cx: &mut Context<Self>) -> Vec<AnyElement> {
        let t = theme(cx);
        let chip = || {
            div()
                .h(px(20.))
                .flex_none()
                .px(px(6.))
                .flex()
                .items_center()
                .gap(px(4.))
                .rounded_full()
                .border_1()
                .border_color(t.colors.border_subtle)
                .text_size(t.text.micro)
                .text_color(t.colors.text_secondary)
        };
        let mut out: Vec<AnyElement> = ids
            .iter()
            .filter_map(|id| self.lookup.labels.get(id))
            .take(2)
            .map(|l| {
                chip()
                    .child(label_dot(l.color))
                    .child(l.name.clone())
                    .into_any_element()
            })
            .collect();
        if ids.len() > 2 {
            out.push(
                chip()
                    .child(format!("+{}", ids.len() - 2))
                    .into_any_element(),
            );
        }
        out
    }

    /// How a row says it waits on others: red when the dates already break that.
    fn blocked_badge(&self, r: &PRow, i: usize, cx: &mut Context<Self>) -> Option<AnyElement> {
        if r.blockers.is_empty() {
            return None;
        }
        let t = theme(cx);
        let color = if r.violated {
            t.colors.danger
        } else {
            t.colors.text_meta
        };
        let names: Vec<&str> = r
            .blockers
            .iter()
            .filter_map(|id| self.lookup.projects.iter().find(|p| p.id == *id))
            .map(|p| p.name.as_str())
            .collect();
        let about = match names.as_slice() {
            [one] => i18n::fill(i18n::t(i18n::MAC_PROJECTS_BLOCKED_BY_ONE), "name", one),
            many => i18n::fill(i18n::t(i18n::MAC_PROJECTS_BLOCKED_BY_MANY), "n", many.len()),
        };
        Some(
            ui::observed(
                div()
                    .id(("project-blocked", i))
                    .role(gpui::Role::Label)
                    .aria_label(if r.violated {
                        i18n::fill(i18n::t(i18n::MAC_PROJECTS_STARTS_TOO_EARLY), "text", &about)
                    } else {
                        about.clone()
                    }),
            )
            .flex_none()
            .flex()
            .items_center()
            .gap(px(4.))
            .text_size(t.text.micro)
            .text_color(color)
            .child(icon("triangle-alert", 12., color))
            .child(about)
            .into_any_element(),
        )
    }

    // ------------------------------------------------------------------ list mode
    /// List mode: grouped project rows.
    pub(super) fn render_projects_list(
        &mut self,
        rows: Vec<PRow>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let mut out: Vec<AnyElement> = vec![];
        let mut n = 0;
        out.push(column_names(cx));
        for (heading, group) in self.grouped_projects(&rows) {
            let (lead, name) = self.heading_parts(heading, cx);
            out.push(
                div()
                    .h(px(38.))
                    .flex_none()
                    .px(px(24.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .relative()
                    .child(ui::row_band(cx).bg(t.colors.group_header))
                    .text_size(t.text.small)
                    .font_weight(FontWeight(500.))
                    .text_color(t.colors.text)
                    .child(lead)
                    .child(name)
                    .child(
                        div()
                            .font_weight(FontWeight(400.))
                            .text_color(t.colors.text_tertiary)
                            .child(group.len().to_string()),
                    )
                    .into_any_element(),
            );
            for r in group {
                out.push(self.render_project_list_row(n, r, cx));
                n += 1;
            }
        }
        div()
            .id("projects-list")
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .overflow_y_scroll()
            .children(out)
            .with_scrollbar()
            .into_any_element()
    }

    fn render_project_list_row(
        &mut self,
        i: usize,
        r: &PRow,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let pid = r.id;
        let frac = r.frac();
        div()
            .id(("project", i))
            .pressable(r.name.clone())
            .h(px(44.))
            .flex_none()
            .pl(px(24.))
            .pr(px(20.))
            .flex()
            .items_center()
            .gap(px(12.))
            .cursor_pointer()
            .hover_row(cx)
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.open_project(pid, window, cx)
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, e: &gpui::MouseDownEvent, _, cx| {
                    this.open_entity_menu(
                        EntityTarget::Project(pid),
                        (f32::from(e.position.x), f32::from(e.position.y)),
                        cx,
                    )
                }),
            )
            .child(
                div()
                    .w(px(NAME_W))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(self.project_glyph(r.icon, r.color, 16.))
                    .child(
                        div()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(t.text.body)
                            .font_weight(FontWeight(500.))
                            .text_color(t.colors.text)
                            .child(r.name.clone()),
                    ),
            )
            .child(div().w(px(HEALTH_W)).flex_none().child(match r.health {
                Some(h) => health_pill(h, cx).into_any_element(),
                None => div().into_any_element(),
            }))
            .child(
                div()
                    .w(px(PRIORITY_W))
                    .flex_none()
                    .child(priority_icon(r.priority, cx)),
            )
            .child(div().w(px(LEAD_W)).flex_none().child(match &r.lead {
                Some((_, n)) => avatar(n, false, 20.).into_any_element(),
                None => icon("circle-user-round", 20., t.colors.text_quaternary).into_any_element(),
            }))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(px(8.))
                    .children(self.blocked_badge(r, i, cx))
                    .children(self.project_label_chips(&r.labels, cx)),
            )
            .child(
                div()
                    .w(px(TARGET_W))
                    .flex_none()
                    .text_size(t.text.small)
                    .text_color(t.colors.text_meta)
                    .child(r.target.map(fmt_day).unwrap_or_default()),
            )
            .child(
                div()
                    .w(px(PROGRESS_W))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(progress_bar("project-progress", frac, 40., 4., cx))
                    .child(
                        div()
                            .text_size(t.text.small)
                            .text_color(t.colors.text_secondary)
                            .child(format!("{}%", (frac * 100.).round() as i64)),
                    ),
            )
            .child(
                div()
                    .w(px(STATUS_W))
                    .flex_none()
                    .child(self.status_chip(r.state, cx)),
            )
            .into_any_element()
    }
}
