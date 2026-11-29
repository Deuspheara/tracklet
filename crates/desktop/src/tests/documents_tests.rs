//! Documents in the app: writing one, templates, comments on a passage, versions, the
//! resource lists and the inbox.
//!
//! Depends on: `popover_tests` (scene boot).
use super::popover_tests::{boot_scene, serial, settle};
use crate::app::*;
use crate::data::{View, document_threads};
use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext};
use model::richtext;
use model::*;
use protocol::Op;
use ui::a11y::named;
use uuid::Uuid;

type Vcx = VisualTestContext;

fn open_new(view: &Entity<Tracklet>, vcx: &mut Vcx) -> Uuid {
    view.update_in(vcx, |t, w, cx| {
        let home = DocHome {
            project: Some(t.lookup.projects[0].id),
            ..Default::default()
        };
        t.create_document(home, None, w, cx);
    });
    settle(view, vcx, false);
    view.read_with(vcx, |t, _| t.doc.as_ref().expect("a page").id)
}

fn text_of(view: &Entity<Tracklet>, vcx: &mut Vcx, id: Uuid) -> String {
    view.read_with(vcx, |t, _| {
        t.sync.read(|c| {
            match c
                .pool
                .get(ModelKind::Document, id)
                .and_then(|r| r.get("content"))
            {
                Some(Value::Bytes(b)) => richtext::to_plain(b),
                _ => String::new(),
            }
        })
    })
}

/// Type into the focused editor, then leave it so that the text is sent.
fn write(view: &Entity<Tracklet>, vcx: &mut Vcx, id: Uuid, text: &str) {
    let body = view.read_with(vcx, |t, _| t.doc.as_ref().expect("page").body.clone());
    view.update_in(vcx, |_, w, cx| crate::app::focus_input(&body, w, cx));
    settle(view, vcx, false);
    vcx.simulate_input(text);
    settle(view, vcx, false);
    vcx.simulate_keystrokes("escape");
    settle(view, vcx, false);
    assert!(text_of(view, vcx, id).contains(text));
}

#[gpui::test]
fn a_document_is_written_shared_and_listed_on_its_project(cx: &mut TestAppContext) {
    let _g = serial();
    // Tall enough for the project page to show its documents.
    let (_fx, view, vcx) = boot_scene(cx, (1440., 1800.));
    let id = open_new(&view, vcx);
    view.read_with(vcx, |t, _| {
        assert_eq!(t.view, View::Document(id));
        assert!(t.is_following(id), "one follows what one starts");
    });
    vcx.simulate_input("Rollout");
    settle(&view, vcx, false);
    view.read_with(vcx, |t, _| {
        assert_eq!(
            t.documents(|d| d.id == id)[0].title,
            "Rollout",
            "typed on arrival"
        );
    });
    write(&view, vcx, id, "Ship it slowly.");
    // Someone else writes at the start: it arrives in the open editor.
    let remote = view.read_with(vcx, |t, _| {
        t.sync.read(|c| {
            match c
                .pool
                .get(ModelKind::Document, id)
                .and_then(|r| r.get("content"))
            {
                Some(Value::Bytes(b)) => b.clone(),
                _ => vec![],
            }
        })
    });
    let (update, _) = richtext::edit(&remote, 0, 0, "Note. ");
    view.update(vcx, |t, cx| {
        t.mutate(
            vec![Op::LoroUpdate {
                model: ModelKind::Document,
                id,
                field: "content".into(),
                update,
            }],
            cx,
        )
    });
    settle(&view, vcx, false);
    view.read_with(vcx, |t, cx| {
        let body = t.doc.as_ref().expect("page").body.read(cx);
        assert_eq!(body.text(), "Note. Ship it slowly.");
    });
    // The project lists it and opens it.
    let project = view.read_with(vcx, |t, _| t.lookup.projects[0].id);
    view.update_in(vcx, |t, w, cx| t.open_project(project, w, cx));
    settle(&view, vcx, true);
    view.read_with(vcx, |t, _| assert!(t.doc.is_none(), "left"));
    let row = vcx.update(|window, _| named(window, "Rollout").bounds());
    vcx.simulate_click(row.center(), Modifiers::default());
    settle(&view, vcx, false);
    view.read_with(vcx, |t, _| assert_eq!(t.view, View::Document(id)));
}

#[gpui::test]
fn passages_are_commented_versions_restored_and_templates_copied(cx: &mut TestAppContext) {
    let _g = serial();
    let (fx, view, vcx) = boot_scene(cx, (1440., 900.));
    let id = open_new(&view, vcx);
    write(&view, vcx, id, "alpha beta gamma");
    view.update_in(vcx, |t, w, cx| {
        // Nothing selected: there is no passage to comment on.
        t.quote_selection(w, cx);
        let d = t.doc.as_ref().expect("page");
        assert!(d.quote.is_none());
        d.body.update(cx, |i, cx| i.select(6..10, cx));
        t.quote_selection(w, cx);
        let d = t.doc.as_ref().expect("page");
        assert_eq!(d.quote, Some(("beta".to_string(), 6)));
        d.comment.update(cx, |i, cx| i.set_text("Why beta?", cx));
        t.submit_document_comment(cx);
    });
    settle(&view, vcx, false);
    let threads = fx.sync.read(|c| document_threads(&c.pool, id));
    let root = threads[0].root.id;
    assert_eq!(threads[0].root.quote, "beta");
    view.update_in(vcx, |t, w, cx| {
        t.reply_to_thread(root, w, cx);
        let d = t.doc.as_ref().expect("page");
        d.comment.update(cx, |i, cx| i.set_text("Because.", cx));
        t.submit_document_comment(cx);
        t.resolve_thread(root, true, cx);
        // The passage is found again from the comment.
        t.show_passage("beta", 6, w, cx);
        let body = t.doc.as_ref().expect("page").body.read(cx);
        assert_eq!(body.selection(), 6..10);
    });
    settle(&view, vcx, false);
    let threads = fx.sync.read(|c| document_threads(&c.pool, id));
    assert_eq!(threads[0].replies.len(), 1);
    assert!(threads[0].root.resolved_at.is_some());

    // A kept version is put back.
    let version = Uuid::from_u128(0x7777);
    view.update(vcx, |t, cx| {
        let row = DocumentVersion {
            id: version,
            team_id: None,
            document_id: id,
            title: "Earlier".into(),
            content: LoroBytes(richtext::from_plain("as it was")),
            author_id: t.me,
            created_at: 1,
        };
        t.mutate(
            vec![Op::Insert {
                model: ModelKind::DocumentVersion,
                id: version,
                fields: model::Entity::to_fields(&row),
            }],
            cx,
        );
        t.restore_version(version, cx);
    });
    settle(&view, vcx, false);
    assert_eq!(text_of(&view, vcx, id), "as it was");

    // As a template, a new document starts from its text and is its own.
    view.update_in(vcx, |t, w, cx| {
        t.set_document_template(id, true, cx);
        t.create_document(DocHome::default(), Some(id), w, cx);
    });
    settle(&view, vcx, false);
    let copy = view.read_with(vcx, |t, _| t.doc.as_ref().expect("page").id);
    assert_ne!(copy, id);
    assert_eq!(text_of(&view, vcx, copy), "as it was");
    view.update_in(vcx, |t, w, cx| t.archive_document(copy, w, cx));
    settle(&view, vcx, false);
    view.read_with(vcx, |t, _| {
        assert_eq!(t.view, View::Documents(None));
        assert!(t.documents(|d| d.id == copy).is_empty());
    });
}
