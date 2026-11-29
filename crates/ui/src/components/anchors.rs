//! Window-space bounds probes so pickers/popovers anchor to elements; capture probes; onboarding marker.
//! Props: `key`/`bounds` registered per frame.
//! States: n/a (non-visual).
//! Entry points: `anchor_probe`/`anchor_of` (static keys), `probe`/`probe_of` (dynamic keys, capture only),
//! `trigger_bounds`/`trigger_bounds_of`/`bounds_of` (dynamic keys, always on: what `anchored_popover` aims at), `OnboardingMode`.
use gpui::prelude::*;
use gpui::{App, Bounds, Global, Pixels, SharedString, canvas};
use std::collections::HashMap;

/// Window-space bounds of probed elements (property chips, rows) so pickers can anchor to them.
#[derive(Default)]
pub struct Anchors(HashMap<&'static str, Bounds<Pixels>>);
impl Global for Anchors {}

/// Window-space bounds of dynamically keyed elements (rows, cards, nav items), recorded only when
/// [`probes_enabled`] so the interaction-capture harness can aim its injected pointer at them.
#[derive(Default)]
pub struct DynAnchors(HashMap<String, Bounds<Pixels>>);
impl Global for DynAnchors {}

/// True under `--capture` / `--record`: dynamic probes cost nothing in the normal app.
pub fn probes_enabled() -> bool {
    static R: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    FORCED.load(std::sync::atomic::Ordering::Relaxed)
        || *R.get_or_init(|| std::env::args().any(|a| a == "--capture" || a == "--record"))
}

static FORCED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Turn the dynamic probes on in tests (they are otherwise capture-only).
pub fn force_probes() {
    FORCED.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// Invisible child recording its parent's bounds under the dynamic `key` (see [`probes_enabled`]).
pub fn probe(key: String) -> impl IntoElement {
    canvas(
        move |bounds, _w, cx| {
            cx.default_global::<DynAnchors>()
                .0
                .insert(key.clone(), bounds);
        },
        |_, _, _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// Record `bounds` under the dynamic `key` from an element's own prepaint.
pub(crate) fn record_probe(cx: &mut App, key: String, bounds: Bounds<Pixels>) {
    cx.default_global::<DynAnchors>().0.insert(key, bounds);
}

/// Bounds recorded by [`probe`] during the last frame.
pub fn probe_of(cx: &App, key: &str) -> Option<Bounds<Pixels>> {
    cx.try_global::<DynAnchors>()
        .and_then(|a| a.0.get(key).copied())
}

/// Invisible child that records its parent's bounds under `key` at prepaint time.
pub fn anchor_probe(key: &'static str) -> impl IntoElement {
    canvas(
        move |bounds, _w, cx| {
            cx.default_global::<Anchors>().0.insert(key, bounds);
        },
        |_, _, _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// Bounds recorded by [`anchor_probe`] during the last frame.
pub fn anchor_of(cx: &App, key: &'static str) -> Option<Bounds<Pixels>> {
    cx.try_global::<Anchors>()
        .and_then(|a| a.0.get(key).copied())
}

/// Window-space bounds of popover triggers (always recorded, any key): see [`trigger_bounds`].
#[derive(Default)]
pub struct TriggerBounds(HashMap<SharedString, Bounds<Pixels>>);
impl Global for TriggerBounds {}

/// Invisible child recording its parent's window-space bounds under `key` every frame (prepaint,
/// so scrolled containers report the on-screen place). Put it inside the trigger of a popover and
/// aim `anchored_popover` at [`trigger_bounds_of`].
pub fn trigger_bounds(key: impl Into<SharedString>) -> impl IntoElement {
    let key: SharedString = key.into();
    canvas(
        move |bounds, _w, cx| {
            cx.default_global::<TriggerBounds>()
                .0
                .insert(key.clone(), bounds);
        },
        |_, _, _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// Bounds recorded by [`trigger_bounds`] during the last frame.
pub fn trigger_bounds_of(cx: &App, key: &str) -> Option<Bounds<Pixels>> {
    cx.try_global::<TriggerBounds>()
        .and_then(|a| a.0.get(key).copied())
}

/// Bounds of `key` from any probe family (trigger, static anchor, dynamic probe), newest API first.
pub fn bounds_of(cx: &App, key: &str) -> Option<Bounds<Pixels>> {
    trigger_bounds_of(cx, key)
        .or_else(|| {
            cx.try_global::<Anchors>()
                .and_then(|a| a.0.get(key).copied())
        })
        .or_else(|| probe_of(cx, key))
}

/// Every recorded probe bounds (triggers, static anchors, dynamic probes) by key: tests compare
/// two snapshots to prove a popover did not shift the page layout.
pub fn all_bounds(cx: &App) -> Vec<(String, Bounds<Pixels>)> {
    let mut v: Vec<(String, Bounds<Pixels>)> = vec![];
    if let Some(a) = cx.try_global::<TriggerBounds>() {
        v.extend(a.0.iter().map(|(k, b)| (k.to_string(), *b)));
    }
    if let Some(a) = cx.try_global::<Anchors>() {
        v.extend(a.0.iter().map(|(k, b)| (k.to_string(), *b)));
    }
    if let Some(a) = cx.try_global::<DynAnchors>() {
        v.extend(a.0.iter().map(|(k, b)| (k.clone(), *b)));
    }
    v.sort_by(|a, b| a.0.cmp(&b.0));
    v
}

/// Forget every recorded probe bounds (tests: an entry stays after its element is gone).
pub fn clear_bounds(cx: &mut App) {
    cx.default_global::<TriggerBounds>().0.clear();
    cx.default_global::<Anchors>().0.clear();
    cx.default_global::<DynAnchors>().0.clear();
}

/// Marker global: render the command palette as the onboarding "Meet the command menu" step.
pub struct OnboardingMode;
impl Global for OnboardingMode {}
