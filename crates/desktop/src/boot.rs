//! Process start-up helpers: tracing/OTLP export, the main window, the app menu and the wiring of
//! outside requests (OS URLs, notification clicks) into the window.
//!
//! Owns: `init_telemetry`, `open_main_window`, `listen_notification_clicks`,
//! `forward_open_requests`. Entry points: called from `main`.
//! Not allowed: app logic (see `root`).
use crate::i18n;
use crate::root;
use crate::services::bundle;
use crate::services::global_hotkey;
use crate::services::notify;
use crate::services::open_requests::{OpenRequest, Opener};
use crate::services::updater;
use crate::services::window_state::{MIN_WINDOW_H, MIN_WINDOW_W};
use futures::StreamExt;
use futures::channel::mpsc::UnboundedReceiver;
use gpui::{
    App, Bounds, Menu, MenuItem, WindowBounds, WindowHandle, WindowOptions, prelude::*, px, size,
};
use web_time::Instant;

/// `OTLP_ENDPOINT` set: export client spans (sync.client.tx / sync.client.delta) as `tracklet-desktop`.
#[cfg(not(target_family = "wasm"))]
pub fn init_telemetry(otlp: Option<&str>) {
    if let Some(ep) = otlp {
        use tracing_subscriber::{EnvFilter, layer::SubscriberExt, util::SubscriberInitExt};
        if let Some(layer) = telemetry::otlp_layer(ep, "tracklet-desktop") {
            let _ = tracing_subscriber::registry()
                .with(
                    EnvFilter::try_from_default_env()
                        .unwrap_or_else(|_| "warn,sync_client=debug".into()),
                )
                .with(layer)
                .try_init();
        }
    }
}

/// The saved window rectangle (`window.json`, read synchronously: a few hundred bytes), if it is
/// still on a connected display.
fn restored_bounds(cx: &App) -> Option<Bounds<gpui::Pixels>> {
    let b = crate::services::window_state::load().bounds?;
    // `load` already raised tiny sizes to the minimum; a stale file can't open a sliver of a window.
    let (w, h) = (b.w.max(MIN_WINDOW_W), b.h.max(MIN_WINDOW_H));
    let r = Bounds::new(gpui::point(px(b.x), px(b.y)), size(px(w), px(h)));
    cx.displays()
        .iter()
        .any(|d| d.bounds().intersects(&r))
        .then_some(r)
}

/// The menu bar (quit with Cmd-Q: an app started from Finder has no terminal to stop it) and the
/// dock menu, which both start a new issue from outside the window.
fn install_app_menu(cx: &mut App, opener: Opener) {
    cx.on_action(|_: &crate::app::Quit, cx| cx.quit());
    cx.on_action(move |_: &crate::app::NewIssueAnywhere, _| opener.compose());
    let new_issue = || {
        MenuItem::action(
            i18n::t(i18n::MAC_MENU_NEW_ISSUE),
            crate::app::NewIssueAnywhere,
        )
    };
    let mut items = vec![new_issue(), MenuItem::separator()];
    if updater::available() {
        cx.on_action(|_: &crate::app::CheckForUpdates, _| updater::check_now());
        items.push(MenuItem::action(
            i18n::t(i18n::MAC_MENU_CHECK_FOR_UPDATES),
            crate::app::CheckForUpdates,
        ));
        items.push(MenuItem::separator());
    }
    items.push(MenuItem::action(
        i18n::t(i18n::MAC_MENU_QUIT_TRACKLET),
        crate::app::Quit,
    ));
    cx.set_menus(vec![Menu::new("Tracklet").items(items)]);
    cx.set_dock_menu(vec![new_issue()]);
}

/// Queue clicks on system notifications. Only call this inside an app bundle: the notification
/// center aborts a process without one. Registering does not ask the user for permission.
pub fn listen_notification_clicks(cx: &mut App, opener: Opener) {
    cx.on_system_notification_response(move |response, _| {
        // Banners have no buttons: only a click on the body means "open".
        if response.action_id.is_none() {
            opener.notification_click(&response.tag);
        }
    });
}

/// Hand queued requests to the window, bringing the app forward for each.
pub fn forward_open_requests(
    window: WindowHandle<root::Root>,
    mut opens: UnboundedReceiver<OpenRequest>,
    cx: &mut App,
) {
    cx.spawn(async move |cx| {
        while let Some(request) = opens.next().await {
            let delivered = window.update(cx, |root, window, cx| {
                cx.activate(true);
                window.activate_window();
                root.open_external(request, window, cx);
            });
            if delivered.is_err() {
                break;
            }
        }
    })
    .detach();
}

/// Hand files dropped on the page to the window.
#[cfg(target_family = "wasm")]
fn forward_drops(window: WindowHandle<root::Root>, cx: &mut App) {
    let (tx, mut rx) = futures::channel::mpsc::unbounded();
    crate::platform::watch_drops(move |files| {
        let _ = tx.unbounded_send(files);
    });
    cx.spawn(async move |cx| {
        while let Some(files) = rx.next().await {
            let delivered = window.update(cx, |root, _, cx| root.files_dropped(files, cx));
            if delivered.is_err() {
                break;
            }
        }
    })
    .detach();
}

/// Open the Tracklet window (saved size and position, else 1360x860 centred) with a `Root` view and quit when the last window closes.
pub fn open_main_window(
    cx: &mut App,
    handle: crate::platform::Io,
    started: Instant,
    opener: Opener,
    opens: UnboundedReceiver<OpenRequest>,
) {
    crate::i18n::choose(&crate::platform::preferred_languages());
    ui::init(cx);
    ui::move_windows_for_real(cx);
    crate::keymap::install(cx);
    // Before the menu, which offers a check only where there is an updater. Only an app bundle
    // has one, so a plain binary and the tests never ask the network.
    updater::follow_betas(crate::screens::beta_updates_wanted());
    if bundle::is_bundled()
        && let Err(e) = updater::start()
    {
        eprintln!("tracklet: no automatic updates: {e}");
    }
    install_app_menu(cx, opener.clone());
    global_hotkey::install(opener.clone());
    if crate::screens::global_shortcut_wanted() {
        global_hotkey::set_enabled(true);
    }
    // Before the app finishes launching, so the click that started it is delivered.
    if bundle::is_bundled() && !notify::suppressed() {
        listen_notification_clicks(cx, opener);
    }
    let bounds = restored_bounds(cx)
        .unwrap_or_else(|| Bounds::centered(None, size(px(1360.), px(860.)), cx));
    let window = cx
        .open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(MIN_WINDOW_W), px(MIN_WINDOW_H))),
                // macOS: no system title bar. The window's own top strip stands there, with the
                // window buttons over it, and moves the window itself (which also spares its
                // buttons the delay AppKit puts on title bar clicks).
                titlebar: Some(gpui::TitlebarOptions {
                    title: Some("Tracklet".into()),
                    appears_transparent: cfg!(target_os = "macos"),
                    traffic_light_position: Some(gpui::point(
                        px(ui::metrics::LIGHTS_X),
                        px(ui::metrics::LIGHTS_Y),
                    )),
                }),
                app_owns_titlebar_drag: cfg!(target_os = "macos"),
                ..Default::default()
            },
            move |window, cx| cx.new(|cx| root::Root::new(handle.clone(), started, window, cx)),
        )
        .expect("open window");
    forward_open_requests(window, opens, cx);
    #[cfg(target_family = "wasm")]
    forward_drops(window, cx);
    cx.activate(true);
    cx.on_window_closed(|cx, _| {
        if cx.windows().is_empty() {
            cx.quit();
        }
    })
    .detach();
}
