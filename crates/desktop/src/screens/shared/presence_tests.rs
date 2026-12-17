//! Unit tests for the exit-presence timing helper.
use super::*;

const D: Duration = Duration::from_millis(120);

#[test]
fn closed_state_lives_for_the_exit_only() {
    let mut r = Registry::default();
    let t0 = Instant::now();
    r.remember("k", Some(&7_u32), t0);
    assert!(r.begin::<u32>("k", D, t0).is_none(), "still open: no ghost");
    r.remember::<u32>("k", None, t0);
    let (s, left, first) = r
        .begin::<u32>("k", D, t0 + Duration::from_millis(40))
        .unwrap();
    assert_eq!((s, first), (7, true));
    assert_eq!(left, Duration::from_millis(80));
    r.end("k", s);
    let (_, _, first) = r
        .begin::<u32>("k", D, t0 + Duration::from_millis(60))
        .unwrap();
    assert!(!first, "timer is armed once");
    assert!(r.begin::<u32>("k", D, t0 + D).is_none(), "expired");
    assert!(!r.0.contains_key("k"), "dropped");
}

#[test]
fn reopening_cancels_the_ghost() {
    let mut r = Registry::default();
    let t0 = Instant::now();
    r.stash("k", String::from("x"), t0);
    assert!(r.begin::<String>("k", D, t0).is_some());
    r.remember("k", Some(&String::from("y")), t0);
    assert!(r.begin::<String>("k", D, t0).is_none());
}

#[test]
fn wrong_type_yields_nothing() {
    let mut r = Registry::default();
    let t0 = Instant::now();
    r.stash("k", 1_u8, t0);
    assert!(r.begin::<u32>("k", D, t0).is_none());
}

#[test]
fn an_overlay_closed_while_off_screen_does_not_come_back() {
    let mut r = Registry::default();
    let t0 = Instant::now();
    r.next_frame();
    r.remember("k", Some(&7_u32), t0);
    // The owner is not drawn for a frame, then comes back.
    r.next_frame();
    r.next_frame();
    r.remember::<u32>("k", None, t0);
    assert!(r.begin::<u32>("k", D, t0).is_none());
}

#[test]
fn an_overlay_closed_on_the_next_frame_fades() {
    let mut r = Registry::default();
    let t0 = Instant::now();
    r.next_frame();
    r.remember("k", Some(&7_u32), t0);
    r.next_frame();
    r.remember::<u32>("k", None, t0);
    assert!(r.begin::<u32>("k", D, t0).is_some());
}

#[test]
fn a_replaced_view_leaves_no_ghost_behind() {
    let mut r = Registry::default();
    let t0 = Instant::now();
    r.next_frame();
    r.remember("k", Some(&7_u32), t0);
    r.forget_all();
    r.next_frame();
    r.remember::<u32>("k", None, t0);
    assert!(r.begin::<u32>("k", D, t0).is_none());
}
