//! The documents list (workspace or one team) and the "Documents" section other pages show.
//! Owns: `render_documents`, `render_document_resources`. Entry points: `View::Documents`, the
//! project overview and the issue page.
//! Depends on: `app/actions/documents.rs`; the page of one document is in `page` and `panel`.
mod page;
mod panel;

use super::*;
use crate::app::DocHome;
use crate::i18n;
use crate::screens::empty_states::{Art, empty_block};
use ui::HoverRowExt as _;

const ROW_H: f32 = 40.;

impl Tracklet {
    pub(crate) fn render_documents(
        &mut self,
        team: Option<Uuid>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let all = self.documents(|d| team.is_none_or(|t| d.team == Some(t)));
        let (templates, docs): (Vec<DocRow>, Vec<DocRow>) =
            all.into_iter().partition(|d| d.template);
        let body = if docs.is_empty() && templates.is_empty() {
            empty_block(
                Art::Issues,
                i18n::t(i18n::MAC_DOCUMENTS_NO_DOCUMENTS_YET),
                Some(i18n::t(i18n::MAC_DOCUMENTS_HINT).into()),
                vec![],
                false,
                cx,
            )
        } else {
            let mut rows: Vec<AnyElement> = vec![];
            for (i, d) in docs.iter().enumerate() {
                rows.push(self.render_document_row(("doc-row", i), d, None, cx));
            }
            if !templates.is_empty() {
                rows.push(
                    div()
                        .h(px(34.))
                        .flex_none()
                        .px(px(24.))
                        .flex()
                        .items_center()
                        .relative()
                        .child(ui::row_band(cx).bg(t.colors.group_header))
                        .text_size(t.text.small)
                        .font_weight(FontWeight(500.))
                        .child(i18n::t(i18n::MAC_DOCUMENTS_TEMPLATES))
                        .into_any_element(),
                );
                for (i, d) in templates.iter().enumerate() {
                    let id = d.id;
                    let home = DocHome {
                        team,
                        ..Default::default()
                    };
                    let copy = ui::bar_text_button(
                        ("doc-from-template", i),
                        i18n::t(i18n::MAC_DOCUMENTS_NEW_FROM_TEMPLATE),
                        Some("plus"),
                        cx,
                    )
                    .accessibility_label(i18n::fill(
                        i18n::t(i18n::MAC_DOCUMENTS_FROM_NAMED),
                        "title",
                        &d.title,
                    ))
                    .when(i == 0, |b| b.child(ui::trigger_bounds("doc-from-template")))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        this.create_document(home, Some(id), window, cx)
                    }))
                    .into_any_element();
                    rows.push(self.render_document_row(("doc-template", i), d, Some(copy), cx));
                }
            }
            div()
                .id("documents-list")
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .overflow_y_scroll()
                .children(rows)
                .with_scrollbar()
                .into_any_element()
        };
        div()
            .id("documents")
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .child(body)
            .into_any_element()
    }

    /// Where a document lives, in words: its project or issue, else its team.
    fn document_place(&self, d: &DocRow) -> String {
        if let Some(issue) = d.issue {
            let id = self.sync.read(|c| {
                c.pool
                    .get(ModelKind::Issue, issue)
                    .map(|r| self.lookup.identifier(r))
            });
            if let Some(id) = id {
                return id;
            }
        }
        let project = d
            .project
            .and_then(|p| self.lookup.projects.iter().find(|x| x.id == p));
        if let Some(p) = project {
            return p.name.clone();
        }
        d.team
            .and_then(|t| self.lookup.team(t))
            .map_or(i18n::t(i18n::MAC_DOCUMENTS_WORKSPACE).into(), |t| {
                t.name.clone()
            })
    }

    fn render_document_row(
        &self,
        id: (&'static str, usize),
        d: &DocRow,
        action: Option<AnyElement>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let doc = d.id;
        div()
            .id(id)
            .pressable(d.title.clone())
            .h(px(ROW_H))
            .flex_none()
            .px(px(24.))
            .flex()
            .items_center()
            .gap(px(10.))
            .cursor_pointer()
            .hover_row(cx)
            .child(icon("file-text", 16., t.colors.text_tertiary))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(t.text.body)
                    .font_weight(FontWeight(500.))
                    .text_color(t.colors.text)
                    .child(d.title.clone()),
            )
            .child(
                div()
                    .text_size(t.text.small)
                    .text_color(t.colors.text_tertiary)
                    .child(self.document_place(d)),
            )
            .child(
                div()
                    .w(px(48.))
                    .flex_none()
                    .text_size(t.text.small)
                    .text_color(t.colors.text_tertiary)
                    .child(ago(d.created_at)),
            )
            .child(avatar(&self.lookup.user_name(d.creator), false, 18.))
            .children(action)
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.set_view(View::Document(doc), window, cx)
            }))
            .into_any_element()
    }

    /// The documents of a project or an issue, with a button to start one. `key` keeps the
    /// element ids of the two hosts apart.
    pub(crate) fn render_document_resources(
        &self,
        key: &'static str,
        home: DocHome,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let docs = self.documents(|d| {
            !d.template
                && (home.project.is_some_and(|p| d.project == Some(p))
                    || home.issue.is_some_and(|i| d.issue == Some(i)))
        });
        let new = div()
            .id((key, 0usize))
            .pressable(i18n::t(i18n::MAC_DOCUMENTS_NEW_DOCUMENT))
            .px(px(6.))
            .py(px(2.))
            .rounded(t.radii.md)
            .cursor_pointer()
            .text_size(t.text.small)
            .text_color(t.colors.text_tertiary)
            .hover(|d| d.text_color(t.colors.text))
            .child(i18n::t(i18n::MAC_DOCUMENTS_NEW_DOCUMENT))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.create_document(home, None, window, cx)
            }));
        let mut out = div().flex().flex_col().w_full().child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .mb(px(4.))
                .text_size(t.text.small)
                .font_weight(FontWeight(500.))
                .text_color(t.colors.text_tertiary)
                .child(i18n::t(i18n::MAC_DOCUMENTS_DOCUMENTS))
                .child(new),
        );
        for (i, d) in docs.iter().enumerate() {
            let doc = d.id;
            out = out.child(
                ui::observed(div().id((key, i + 1)).pressable(d.title.clone()))
                    .h(px(30.))
                    .px(px(4.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .rounded(t.radii.md)
                    .cursor_pointer()
                    .text_size(t.text.body)
                    .text_color(t.colors.text)
                    .hover_bg(t.colors.row_hover, t.radii.md)
                    .child(icon("file-text", 14., t.colors.text_tertiary))
                    .child(div().min_w_0().truncate().child(d.title.clone()))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.set_view(View::Document(doc), window, cx)
                    })),
            );
        }
        out.into_any_element()
    }
    /// The list's action in the location bar: a new document of the team showing, if any.
    pub(crate) fn render_documents_actions(
        &mut self,
        team: Option<Uuid>,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let home = DocHome {
            team,
            ..Default::default()
        };
        vec![
            ui::bare_text_button(
                "doc-new",
                i18n::t(i18n::MAC_DOCUMENTS_NEW_DOCUMENT),
                Some("plus"),
                cx,
            )
            .child(ui::trigger_bounds("doc-new"))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.create_document(home, None, window, cx)
            }))
            .into_any_element(),
        ]
    }
}

impl Tracklet {
    /// The title a document goes by in headers and breadcrumbs.
    pub(crate) fn document_name(&self, id: Uuid) -> String {
        self.documents(|d| d.id == id).pop().map_or_else(
            || i18n::t(i18n::MAC_DOCUMENTS_DOCUMENT).to_string(),
            |d| d.title,
        )
    }
}
