//! Pre-filled new issue links, from the link to the composer and back.
//!
//! Depends on: `popover_tests` (scene boot).
use super::popover_tests::{boot_scene, serial, settle};
use crate::app::*;
use crate::data::View;
use crate::services::deep_link::{DeepLink, parse};
use gpui::TestAppContext;

#[gpui::test]
fn a_link_fills_the_composer_and_what_is_on_screen_makes_one(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, (1440., 900.));
    let (url, team, project, label) = view.read_with(vcx, |t, _| {
        let team = &t.lookup.teams[1];
        let project = &t.lookup.projects[0];
        let label = t.lookup.workspace_labels()[0].name.clone();
        let url = format!(
            "tracklet://new?team={}&title=From+a+link&description=One%0ATwo&priority=High\
             &assignee=me&status=todo&labels={},Nothing&project={}",
            team.key,
            label.replace(' ', "%20"),
            project.name.replace(' ', "%20"),
        );
        (url, team.id, project.id, label)
    });
    view.update_in(vcx, |t, w, cx| {
        t.open_deep_link(&url, w, cx);
    });
    settle(&view, vcx, false);
    view.read_with(vcx, |t, cx| {
        let c = t.create.as_ref().expect("the composer");
        assert_eq!(c.title.read(cx).text(), "From a link");
        assert_eq!(c.desc.read(cx).text(), "One\nTwo");
        assert_eq!((c.team, c.priority), (team, 2));
        assert_eq!(c.assignee, Some(t.me));
        assert_eq!(c.project, Some(project));
        assert!(c.state.is_some());
        assert_eq!(c.labels.len(), 1, "{label}");
        let said = t.toasts.iter().any(|x| x.0.contains("labels"));
        assert!(said, "what was not found is named");
    });
    // A second link never overwrites what is being written.
    view.update_in(vcx, |t, w, cx| {
        t.open_deep_link("tracklet://new?title=Other", w, cx);
    });
    settle(&view, vcx, false);
    view.update_in(vcx, |t, w, cx| {
        let c = t.create.as_ref().expect("still there");
        assert_eq!(c.title.read(cx).text(), "From a link");
        t.close_overlay(w, cx);
        t.set_view(View::Project(project), w, cx);
        let link = t.new_issue_link();
        assert!(link.project.is_some() && link.title.is_none());
        let text = crate::services::new_issue_link::format(&link);
        assert_eq!(parse(&text), Some(DeepLink::NewIssue(Box::new(link))));
        assert!(t.overlay == Overlay::None);
    });
}
