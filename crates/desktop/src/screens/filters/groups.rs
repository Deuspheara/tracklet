//! Filter groups in the filter bar: each is a bordered run of chips matching "any of" or "all of",
//! with its own nested groups, buttons to add to it and to remove it.
//!
//! Owns: `render_filter_groups`, `edit_group`, `add_to_group`. Entry points: the filter bar;
//! "Add filter group" of the filter menu.
//! Depends on: `chips` (the chips themselves, numbered in `Filter::flat` order).
use super::*;
use crate::data::GROUP_DEPTH;
use crate::i18n;

/// Whose filter a group belongs to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Owner {
    /// The open saved view's own filter.
    View,
    /// The filter added on this page.
    Page,
}

impl Owner {
    fn tag(self) -> &'static str {
        match self {
            Owner::View => "view",
            Owner::Page => "page",
        }
    }
}

impl Tracklet {
    /// Change the group at `path` of `owner`'s filter, then drop what was left empty.
    pub(crate) fn edit_group(
        &mut self,
        owner: Owner,
        path: &[usize],
        change: impl FnOnce(&mut Filter),
        cx: &mut Context<Self>,
    ) {
        match owner {
            Owner::View => {
                let Some(saved) = &mut self.fx.saved else {
                    return;
                };
                if let Some(g) = saved.filter.group_mut(path) {
                    change(g);
                }
                saved.filter.prune();
                self.apply_filter_change(cx);
            }
            Owner::Page => self.edit_filter(
                |f| {
                    if let Some(g) = f.group_mut(path) {
                        change(g);
                    }
                },
                cx,
            ),
        }
    }

    /// Open the filter menu with what it picks going into the group at `path` of the page's
    /// filter, which is created when the first value is chosen.
    pub(crate) fn add_to_group(
        &mut self,
        path: Vec<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_menu(Menu::new(MenuKind::Filter), window, cx);
        self.fx.group_target = Some(path);
    }

    /// The groups of `filter`, whose first chip after the plain ones is number `next`.
    pub(crate) fn render_filter_groups(
        &mut self,
        owner: Owner,
        filter: &Filter,
        next: &mut usize,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let mut out = vec![];
        for (g, group) in filter.groups.iter().enumerate() {
            out.push(self.render_filter_group(owner, vec![g], group, next, cx));
        }
        out
    }

    fn render_filter_group(
        &mut self,
        owner: Owner,
        path: Vec<usize>,
        group: &Filter,
        next: &mut usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let tag = path
            .iter()
            .fold(owner.tag().to_string(), |s, i| format!("{s}-{i}"));
        let id = |what: &str| gpui::SharedString::from(format!("fx-group-{what}:{tag}"));
        let text_button = |name: gpui::SharedString, label: &'static str, says: &'static str| {
            div()
                .id(name)
                .pressable(says)
                .h(px(20.))
                .px(px(5.))
                .flex()
                .flex_none()
                .items_center()
                .rounded_full()
                .text_size(t.text.small)
                .text_color(t.colors.text_tertiary)
                .cursor_pointer()
                .hover_bg(t.colors.row_hover, t.radii.pill)
                .child(label)
        };
        let (label, says) = if group.any {
            (
                i18n::t(i18n::MAC_LISTS_ANY_OF),
                i18n::t(i18n::MAC_LISTS_GROUP_ANY),
            )
        } else {
            (
                i18n::t(i18n::MAC_LISTS_ALL_OF),
                i18n::t(i18n::MAC_LISTS_GROUP_ALL),
            )
        };
        let toggle_path = path.clone();
        let mut row = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(4.))
            .p(px(2.))
            .rounded(t.radii.md)
            .border_1()
            .border_color(t.colors.border_strong)
            .child(text_button(id("match"), label, says).on_click(cx.listener(
                move |this, _: &ClickEvent, _, cx| {
                    this.edit_group(owner, &toggle_path, |g| g.any = !g.any, cx)
                },
            )));
        for clause in group.all_clauses() {
            row = row.child(self.render_filter_chip(*next, &clause, cx));
            *next += 1;
        }
        for (g, inner) in group.groups.iter().enumerate() {
            let mut below = path.clone();
            below.push(g);
            row = row.child(self.render_filter_group(owner, below, inner, next, cx));
        }
        if owner == Owner::Page {
            let into = path.clone();
            row = row.child(
                text_button(
                    id("add"),
                    "+",
                    i18n::t(i18n::MAC_LISTS_ADD_ACONDITION_TO_THIS_GROUP),
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.add_to_group(into.clone(), window, cx)
                })),
            );
            if path.len() < GROUP_DEPTH {
                let mut below = path.clone();
                below.push(group.groups.len());
                row = row.child(
                    text_button(
                        id("nest"),
                        "+ group",
                        i18n::t(i18n::MAC_LISTS_ADD_AGROUP_INSIDE_THIS_ONE),
                    )
                    .on_click(cx.listener(
                        move |this, _: &ClickEvent, window, cx| {
                            this.add_to_group(below.clone(), window, cx)
                        },
                    )),
                );
            }
        }
        row.child(
            text_button(
                id("remove"),
                "\u{d7}",
                i18n::t(i18n::MAC_LISTS_REMOVE_THIS_GROUP),
            )
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.edit_group(owner, &path, |g| *g = Filter::default(), cx)
            })),
        )
        .into_any_element()
    }
}
