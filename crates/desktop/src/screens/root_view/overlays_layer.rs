//! Overlay layers of the root view: settings/project dialogs, palette/create/picker, debug panel, toasts, menus.
//!
//! Owns: `EarlyLayers`, `LateLayers` and the `Tracklet::collect_*_layers` / `add_*_layers` helpers.
//! Entry points: `collect_early_layers`, `collect_late_layers`, `LateLayers::attach`.
//! Depends on: `palette`, `pickers`, `create_issue`, `debug_panel`, `toasts`, `settings`.
use super::*;

use gpui::{Div, Stateful};

/// Layers computed before the main pane (their render may update state the pane reads).
pub(crate) struct EarlyLayers {
    pub settings: Option<AnyElement>,
    pub project: Option<AnyElement>,
}

/// Layers computed after the main pane.
pub(crate) struct LateLayers {
    pub toasts: Option<AnyElement>,
    pub overlay: Option<AnyElement>,
    pub debug: Option<AnyElement>,
    pub menus: Vec<AnyElement>,
    pub help: Option<AnyElement>,
    pub offline_banner: Option<AnyElement>,
    pub invite: Option<AnyElement>,
}

impl Tracklet {
    /// Settings dialogs and the project dialog.
    pub(crate) fn collect_early_layers(
        &mut self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> EarlyLayers {
        let settings = self.render_settings_overlay(cx);
        let project = self.render_project_dialog_overlay(window, cx);
        EarlyLayers { settings, project }
    }

    /// Toasts, palette/create/picker, debug panel, menus, help sheet and the offline banner.
    pub(crate) fn collect_late_layers(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> LateLayers {
        let toasts = self.render_toasts(cx);
        let overlay = match self.overlay {
            Overlay::Palette => Some(self.render_palette_overlay(cx)),
            Overlay::Create => Some(self.render_create_overlay(cx)),
            Overlay::Picker => Some(self.render_picker_overlay(cx)),
            Overlay::Import => Some(self.render_import_overlay(cx)),
            Overlay::None => self.render_overlay_exit(cx),
        };
        if self.overlay != Overlay::None {
            shared::presence::reopen("overlay");
        } else {
            ui::forget_choice("list");
            ui::forget_choice("calendar");
        }
        let debug = self.debug.then(|| self.render_debug_panel(cx));
        let mut menus = self.render_menu_overlays(window, cx);
        menus.extend(shared::popover::leaving(
            self,
            cx,
            "entity-menu",
            |t| t.nav.entity_menu,
            |t, v| t.nav.entity_menu = v,
            |t, cx| t.render_entity_menu(window, cx),
        ));
        if let View::Settings(page) = self.view {
            menus.extend(shared::popover::leaving_inline(
                self,
                cx,
                "settings-menu",
                |t| t.settings.menu.clone(),
                |t, v| t.settings.menu = v,
                |t, cx| drop(t.render_settings_page(page, cx)),
            ));
        }
        let help = self.render_help_sheet(cx);
        let offline_banner = self.render_offline_banner(cx);
        let invite = self.render_invite_prompt(window, cx);
        LateLayers {
            toasts,
            overlay,
            debug,
            menus,
            help,
            offline_banner,
            invite,
        }
    }
}

/// Stack the layers over `root` in paint order (first child is lowest).
pub(crate) fn attach_layers(
    root: Stateful<Div>,
    late: LateLayers,
    early: EarlyLayers,
) -> Stateful<Div> {
    root.children(late.overlay)
        .children(late.offline_banner)
        .children(late.menus)
        .children(late.help)
        .children(early.settings)
        .children(early.project)
        .children(late.debug)
        .children(late.toasts)
        .children(late.invite)
}
