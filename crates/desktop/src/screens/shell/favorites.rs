//! Sidebar FAVORITES section: starred issues, projects, views and cycles with drag-to-reorder.
//!
//! Owns: `render_favorites_section`, `DragFav` (drag payload). Before the user stars anything the
//! legacy `Prefs::sidebar_favorites` / default rows are shown (scene parity).
//! Entry points: called from `sidebar`. State: `NavState::favorites`; mutations: `app/actions/favorites.rs`.
use super::nav_item::fold_rows;
use super::*;
use crate::i18n;
use crate::screens::settings::SideFav;
use crate::services::window_state::Favorite;

/// Drag payload of a favourite row: its index in the list and its label (for the ghost).
#[derive(Clone)]
pub(crate) struct DragFav {
    from: usize,
    label: String,
}

/// What a favourite looks like in the sidebar.
struct FavLook {
    label: String,
    icon: &'static str,
    tint: Option<Hsla>,
}

impl Tracklet {
    /// The section label and rows; empty when there is nothing to show.
    pub(crate) fn render_favorites_section(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let favs = self.nav.favorites.clone();
        if !favs.touched && favs.items.is_empty() {
            return self.render_legacy_favorites(cx);
        }
        if favs.items.is_empty() {
            return vec![];
        }
        let header =
            self.render_section_label(i18n::t(i18n::MAC_SHELL_FAVORITES), SECTION_FAVORITES, cx);
        let mut out = vec![];
        let spot = self.active_spot();
        for (ix, f) in favs.items.iter().enumerate() {
            if let Some(look) = self.favorite_look(f) {
                let active = spot == Some(NavSpot::Favorite(f.id));
                out.push(self.render_favorite_row(ix, f.clone(), look, active, cx));
            }
        }
        // Drop zone after the last row (drag a favourite to the end).
        let n = favs.items.len();
        out.push(
            div()
                .id("fav-end")
                .mx(px(SIDE_X))
                .h(px(6.))
                .flex_none()
                .drag_over::<DragFav>(|s, _, _, cx| {
                    s.border_t_2().border_color(theme(cx).colors.accent)
                })
                .on_drop(
                    cx.listener(move |this, d: &DragFav, _, cx| this.move_favorite(d.from, n, cx)),
                )
                .into_any_element(),
        );
        let open = self.nav.is_open(SECTION_FAVORITES);
        vec![header, fold_rows("favorite-rows", open, out)]
    }

    fn favorite_look(&self, f: &Favorite) -> Option<FavLook> {
        let l = &self.lookup;
        Some(match FavKind::parse(&f.kind)? {
            FavKind::Issue => {
                let (ident, title) = self.sync.read(|c| {
                    c.pool
                        .get(ModelKind::Issue, f.id)
                        .map(|r| (l.identifier(r), r.str("title").to_string()))
                })?;
                FavLook {
                    label: format!("{ident}  {title}"),
                    icon: "circle-dot",
                    tint: None,
                }
            }
            FavKind::Project => {
                let p = l.projects.iter().find(|p| p.id == f.id)?;
                FavLook {
                    label: p.name.clone(),
                    icon: "box",
                    tint: Some(p.color),
                }
            }
            FavKind::View => {
                let v = l.views.iter().find(|v| v.0 == f.id)?;
                FavLook {
                    label: v.1.clone(),
                    icon: "layers",
                    tint: None,
                }
            }
            FavKind::Cycle => {
                let c = l.cycles.iter().find(|c| c.id == f.id)?;
                FavLook {
                    label: c.name.clone(),
                    icon: "repeat",
                    tint: None,
                }
            }
        })
    }

    fn render_favorite_row(
        &self,
        ix: usize,
        f: Favorite,
        look: FavLook,
        active: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let label = look.label.clone();
        self.nav_row_base(
            "nav-fav",
            look.icon,
            look.label,
            active,
            0.,
            look.tint,
            true,
            f.id.to_string(),
            cx,
            None,
        )
        .on_click(
            cx.listener(move |this, _: &ClickEvent, window, cx| this.open_favorite(&f, window, cx)),
        )
        .on_drag(
            DragFav {
                from: ix,
                label: label.clone(),
            },
            |d: &DragFav, _p, _w, cx| cx.new(|_| Ghost(d.label.clone())),
        )
        .drag_over::<DragFav>(|s, _, _, cx| s.border_t_2().border_color(theme(cx).colors.accent))
        .on_drop(cx.listener(move |this, d: &DragFav, _, cx| this.move_favorite(d.from, ix, cx)))
        .into_any_element()
    }

    /// The projects listed under Favorites until the user stars something.
    pub(super) fn default_favorite_projects(&self) -> Vec<Uuid> {
        let l = &self.lookup;
        match &self.settings.prefs.sidebar_favorites {
            Some(favs) => favs
                .iter()
                .filter_map(|f| l.projects.iter().find(|p| p.name == f.name))
                .map(|p| p.id)
                .collect(),
            None => l.projects.iter().take(2).map(|p| p.id).collect(),
        }
    }

    /// Rows from `Prefs::sidebar_favorites` or the first two projects (until the user stars something).
    fn render_legacy_favorites(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let l = self.lookup.clone();
        let favs: Vec<SideFav> = match &self.settings.prefs.sidebar_favorites {
            Some(f) => f.clone(),
            None => l
                .projects
                .iter()
                .take(2)
                .enumerate()
                .map(|(i, p)| SideFav {
                    name: p.name.clone(),
                    icon: ["lightbulb", "rocket"][i % 2].into(),
                    depth: 0,
                    folder: false,
                    suffix: String::new(),
                    color: None,
                })
                .collect(),
        };
        if favs.is_empty() {
            return vec![];
        }
        let header =
            self.render_section_label(i18n::t(i18n::MAC_SHELL_FAVORITES), SECTION_FAVORITES, cx);
        let mut out = vec![];
        let spot = self.active_spot();
        for fav in &favs {
            let proj = l.projects.iter().find(|p| p.name == fav.name);
            let target = proj.map(|p| View::Project(p.id));
            let active = proj.is_some_and(|p| spot == Some(NavSpot::Favorite(p.id)));
            let tint = proj.map(|p| p.color);
            out.push(self.render_fav_row(fav, tint, active, target, cx));
        }
        let open = self.nav.is_open(SECTION_FAVORITES);
        vec![header, fold_rows("legacy-favorite-rows", open, out)]
    }
}
