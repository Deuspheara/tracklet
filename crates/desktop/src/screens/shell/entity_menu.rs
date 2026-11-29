//! Context menu of a saved view (sidebar row) or a project (list row): favourite star plus the
//! entity's own actions (rename, share, duplicate, delete / edit), as a `ui::nav_menu`.
//!
//! Owns: `render_entity_menu`. State: `NavState::entity_menu`; actions: `app/actions/favorites.rs`.
//! Entry points: called from the root view's late layers.
use super::*;

/// What a menu row does once the menu has closed.
type Run = Box<dyn Fn(&mut Tracklet, &mut Window, &mut Context<Tracklet>)>;

/// Menu panel width (px).
const MENU_W: f32 = 200.;

impl Tracklet {
    /// The open entity menu with its click-away backdrop; `None` when closed.
    pub(crate) fn render_entity_menu(
        &mut self,
        _window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let m = self.nav.entity_menu?;
        let t = theme(cx);
        let (kind, id) = Self::entity_favorite(m.target);
        let starred = self.nav.favorites.contains(kind, id);
        let item = |this_cx: &mut Context<Self>,
                    key: &'static str,
                    label: &'static str,
                    ic: &'static str,
                    danger: bool,
                    run: Run| {
            let t = theme(this_cx);
            let tint = if danger {
                t.colors.danger
            } else {
                t.colors.text_tertiary
            };
            let row = menu_row(key, danger, this_cx)
                .child(icon(ic, 14., tint))
                .child(label);
            let act = shared::popover::dismiss_with(this_cx, move |this, window, cx| {
                this.close_entity_menu(cx);
                run(this, window, cx);
            });
            ui::NavItem::new(row, act).label(label)
        };
        let star_label = if starred {
            "Remove from favorites"
        } else {
            "Add to favorites"
        };
        let star_row = menu_row("em-favorite", false, cx)
            .child(icon(
                "star",
                14.,
                if starred {
                    t.colors.warn
                } else {
                    t.colors.text_tertiary
                },
            ))
            .child(star_label);
        let star = ui::NavItem::new(
            star_row,
            shared::popover::dismiss_with(cx, move |this, _, cx| {
                this.close_entity_menu(cx);
                this.toggle_favorite(kind, id, cx);
            }),
        )
        .label(star_label);
        let name = match m.target {
            EntityTarget::View(_) => "View actions",
            EntityTarget::Project(_) => "Project actions",
        };
        let items = match m.target {
            EntityTarget::View(vid) => {
                // Only the owner and admins may change or remove a view.
                let locked = !self.can_edit_view(vid);
                vec![
                    item(
                        cx,
                        "em-open",
                        "Open view",
                        "layers",
                        false,
                        Box::new(move |this, window, cx| {
                            this.set_view(View::Saved(vid), window, cx)
                        }),
                    ),
                    item(
                        cx,
                        "em-rename",
                        "Rename…",
                        "pencil",
                        false,
                        Box::new(move |this, _, cx| this.open_save_view_dialog(Some(vid), cx)),
                    )
                    .disabled(locked),
                    item(
                        cx,
                        "em-share",
                        "Share…",
                        "users",
                        false,
                        Box::new(move |this, _, cx| this.open_save_view_dialog(Some(vid), cx)),
                    )
                    .disabled(locked),
                    item(
                        cx,
                        "em-duplicate",
                        "Duplicate",
                        "copy",
                        false,
                        Box::new(move |this, _, cx| {
                            this.duplicate_view(vid, cx);
                        }),
                    ),
                    star,
                    item(
                        cx,
                        "em-delete",
                        "Delete",
                        "trash-2",
                        true,
                        Box::new(move |this, window, cx| {
                            this.delete_view_from_menu(vid, window, cx)
                        }),
                    )
                    .disabled(locked),
                ]
            }
            EntityTarget::Project(pid) => vec![
                item(
                    cx,
                    "em-open",
                    "Open project",
                    "box",
                    false,
                    Box::new(move |this, window, cx| this.open_project(pid, window, cx)),
                ),
                item(
                    cx,
                    "em-edit",
                    "Edit project…",
                    "pencil",
                    false,
                    Box::new(move |this, window, cx| {
                        this.open_project_dialog(Some(pid), window, cx)
                    }),
                ),
                star,
            ],
        };
        Some(
            ui::nav_menu(
                "entity-menu-pop",
                name,
                ui::Target::Point(gpui::point(px(m.x), px(m.y))),
                popover_shell(MENU_W, cx),
            )
            .items(items)
            .page(format!("{:?}", m.target))
            .gap(px(0.))
            .on_close(shared::popover::dismiss_with(cx, |this, _, cx| {
                this.close_entity_menu(cx)
            }))
            .into_any_element(),
        )
    }
}
