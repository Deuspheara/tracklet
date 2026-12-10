//! Tracklet desktop: a local-first issue tracker. Every read comes from the in-memory object
//! pool; every write applies optimistically in the same frame and syncs in the background.
//!
//! Owns: module wiring and `main`. Layers: `view` (screens), `app`/`data` (state and actions),
//! `services` (side effects), `harness` (dev/test only), `root` (sign-in and session).

// The `Send` check of the connect task walks deep through the CRDT types inside the sync handle.
#![recursion_limit = "256"]

mod app;
mod boot;
mod cli;
mod data;
mod harness;
mod i18n;
mod keymap;
mod platform;
mod root;
mod screens;
mod services;

// Old module paths, kept so `crate::capture::X`, `crate::fixture::X`, ... keep resolving.
pub(crate) use harness::frames;
#[cfg(not(target_family = "wasm"))]
#[allow(unused_imports)]
pub(crate) use harness::{bench, capture, fixtures as fixture, record};
#[allow(unused_imports)]
pub(crate) use services::{api_client, attach, notify};

#[cfg(test)]
mod tests;

use gpui::App;
use gpui_platform::application;
use web_time::Instant;

/// The page runs the same window as the desktop (`scripts/web_build.sh`).
#[cfg(target_family = "wasm")]
fn main() {
    let started = Instant::now();
    gpui_platform::web_init();
    let (opener, opens) = services::open_requests::channel();
    let app = application().with_assets(ui::Assets);
    let links = opener.clone();
    platform::watch_address(move |link| links.urls(vec![link]));
    platform::watch_session();
    platform::watch_right_click();
    let running = app.run_embedded(move |cx: &mut App| {
        boot::open_main_window(cx, platform::Io, started, opener, opens);
    });
    // The page owns the app for as long as it is open.
    std::mem::forget(running);
}

#[cfg(not(target_family = "wasm"))]
fn main() {
    let started = Instant::now();
    // Decided before anything starts: only a bare run (or a harness run) reaches a window.
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    let mode = match cli::classify(&args) {
        Ok(cli::Mode::Help) => return println!("{}", cli::USAGE),
        Ok(cli::Mode::Version) => return println!("tracklet {}", env!("CARGO_PKG_VERSION")),
        Ok(cli::Mode::UpdaterCheck) => match services::updater::start() {
            Ok(()) => return println!("the updater starts"),
            Err(e) => {
                eprintln!("tracklet: {e}");
                std::process::exit(1);
            }
        },
        Ok(mode) => mode,
        Err(e) => {
            eprintln!("tracklet: {e}\n\n{}", cli::USAGE);
            std::process::exit(2);
        }
    };
    let capture_args = capture::parse();
    let bench_out = bench::parse();
    // Finder gives an app no shell variables; the plain binary keeps reading only its environment.
    if services::bundle::is_bundled() && capture_args.is_none() && bench_out.is_none() {
        // SAFETY: nothing has started a thread yet.
        unsafe { services::launch_config::apply() };
    }
    // Before the crash reports, which send over https too.
    services::tls::use_one_provider();
    // Crash reports (official builds only), before anything else starts: in the crash reporter
    // process, a second copy of this binary, `start` never returns.
    let _crash_reports = matches!(mode, cli::Mode::Gui | cli::Mode::CrashTest(_))
        .then(|| services::crash_reports::start(screens::crash_reports_wanted))
        .flatten();
    if let cli::Mode::CrashTest(test) = mode
        && let Err(e) = services::crash_reports::crash_test(test)
    {
        eprintln!("tracklet: {e}");
        std::process::exit(1);
    }
    // Before anything draws: CoreGraphics reads the setting once.
    ui::turn_font_smoothing_off();
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .thread_name("tracklet-io")
        .build()
        .expect("tokio runtime");
    let handle = rt.handle().clone();
    // Keep the runtime alive for the lifetime of the app.
    let _rt = rt;
    let _enter = handle.enter();
    let otlp = std::env::var("OTLP_ENDPOINT").ok();
    boot::init_telemetry(otlp.as_deref());
    let (opener, opens) = services::open_requests::channel();
    let app = application().with_assets(ui::Assets);
    // Registered before `run`: the URL that launched the app arrives while it starts.
    let urls = opener.clone();
    app.on_open_urls(move |u| urls.urls(u));
    app.run(move |cx: &mut App| {
        if let Some(out) = bench_out.clone() {
            bench::run(cx, out);
        } else if let Some(a) = capture_args.clone() {
            capture::run(cx, a);
        } else {
            boot::open_main_window(cx, handle.clone(), started, opener, opens);
        }
    });
    if otlp.is_some() {
        telemetry::shutdown();
    }
}
