//! Cycle capacity, starting a cycle early, its description, the auto-add setting and archiving.
//!
//! Depends on: `popover_tests` (scene boot).
use super::popover_tests::{boot_scene, serial, settle};
use super::sidebar_click_tests::{click, go};
use crate::app::Tracklet;
use crate::data::{View, today};
use gpui::TestAppContext;
use model::*;
use protocol::Op;
use uuid::Uuid;

#[gpui::test]
fn capacity_comes_from_the_last_cycles_and_an_early_start_ends_the_running_one(
    cx: &mut TestAppContext,
) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, (1440., 900.));
    let (past, running, next) = (
        Uuid::from_u128(0xc1),
        Uuid::from_u128(0xc2),
        Uuid::from_u128(0xc3),
    );
    let team = view.update(vcx, |t, cx| {
        let team = t.lookup.teams[0].id;
        // Only these three cycles.
        let mut ops: Vec<Op> = t
            .lookup
            .cycles
            .iter()
            .filter(|c| c.team == team)
            .map(|c| Op::Delete {
                model: ModelKind::Cycle,
                id: c.id,
            })
            .collect();
        let now = today();
        for (id, number, starts, ends) in [
            (past, 1, now - 30, now - 17),
            (running, 2, now - 5, now + 8),
            (next, 3, now + 9, now + 22),
        ] {
            let row = Cycle {
                id,
                team_id: team,
                number,
                name: format!("Cycle {number}"),
                starts_at: starts,
                ends_at: ends,
            };
            ops.push(Op::Insert {
                model: ModelKind::Cycle,
                id,
                fields: model::Entity::to_fields(&row),
            });
        }
        t.mutate(ops, cx);
        // Two issues finished in the past cycle, 3 and 5 points.
        let done = t
            .lookup
            .states
            .values()
            .find(|s| s.team == team && s.kind == STATE_DONE)
            .expect("a done status")
            .id;
        let ids: Vec<Uuid> = t.sync.read(|c| {
            let mut v: Vec<Uuid> = c
                .pool
                .by_index(ModelKind::Issue, "team_id", team)
                .map(|r| r.id)
                .collect();
            v.sort();
            v
        });
        for (issue, points) in ids.iter().zip([3, 5]) {
            t.set_field(&[*issue], "cycle_id", Value::Id(past), cx);
            t.set_field(&[*issue], "state_id", Value::Id(done), cx);
            t.set_estimate(&[*issue], Some(points), cx);
        }
        let capacity = t.cycle_capacity(team).expect("a finished cycle");
        assert_eq!((capacity.amount, capacity.points), (8., true));
        assert_eq!(t.cycle_planned(past, capacity).amount, 8.);
        t.start_cycle_now(next, cx);
        team
    });
    settle(&view, vcx, false);
    view.update_in(vcx, |t, window, cx| {
        let cycle = |id: Uuid| t.lookup.cycles.iter().find(|c| c.id == id).cloned();
        assert_eq!(cycle(next).map(|c| c.starts), Some(today()));
        assert_eq!(cycle(running).map(|c| c.ends), Some(today() - 1));
        t.set_view(View::Cycle(next), window, cx);
        t.open_cycle_dialog(Some(next), window, cx);
        t.proj
            .summary
            .update(cx, |i, cx| i.set_text("Ship the importer", cx));
        t.submit_project_dialog(cx);
        assert_eq!(t.cycle_note(next), "Ship the importer");
        assert_eq!(t.cycle_auto_add(team), (false, false));
        t.set_cycle_auto_add(team, (true, false), cx);
        assert_eq!(t.cycle_auto_add(team), (true, false));
    });
}

#[gpui::test]
fn a_finished_cycle_is_archived_and_restored_from_the_team_archive(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, (1440., 900.));
    let today = crate::data::today();
    let (cycle, team) = view.read_with(vcx, |t, _| {
        let done = t.lookup.cycles.iter().find(|c| c.ends < today);
        let done = done.expect("a finished cycle");
        (done.id, done.team)
    });
    let running = Uuid::from_u128(0xc9);
    view.update(vcx, |t, cx| {
        let row = Cycle {
            id: running,
            team_id: team,
            number: 99,
            name: "Running".into(),
            starts_at: today - 1,
            ends_at: today + 5,
        };
        let op = Op::Insert {
            model: ModelKind::Cycle,
            id: running,
            fields: model::Entity::to_fields(&row),
        };
        t.mutate(vec![op], cx);
    });
    settle(&view, vcx, false);
    let listed = |view: &gpui::Entity<Tracklet>, vcx: &mut gpui::VisualTestContext| {
        view.read_with(vcx, |t, _| t.cycle_rows().iter().any(|r| r.id == cycle))
    };
    assert!(listed(&view, vcx));
    view.update(vcx, |t, cx| t.archive_cycle(running, cx));
    view.read_with(vcx, |t, _| {
        let still = t.lookup.cycles.iter().find(|c| c.id == running);
        assert_eq!(still.unwrap().archived_at, None, "it has not ended");
    });
    go(&view, vcx, View::TeamCycles(team));
    view.update(vcx, |t, cx| {
        t.proj.cycle_menu = Some(cycle);
        cx.notify();
    });
    settle(&view, vcx, false);
    click(&view, vcx, "menu:cm-archive");
    assert!(!listed(&view, vcx));
    go(&view, vcx, View::Archive(team));
    click(&view, vcx, &format!("restore-cycle-{cycle}"));
    assert!(listed(&view, vcx));
}
