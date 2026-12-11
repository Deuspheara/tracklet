//! Pre-filled new issue links: opening the composer from one, and writing the link of what is
//! on screen (the open issue's properties, else the page's team, project and filters).
//! Owns: `Tracklet::{open_prefilled, copy_new_issue_link, new_issue_link}`.
//! Entry points: `tracklet://new` links, the command menu.
//! Not allowed: creating anything.
use crate::app::{Overlay, Tracklet};
use crate::data::{View, priority_name};
use crate::i18n;
use crate::services::new_issue_link::{self, NewIssueLink};
use gpui::{ClipboardItem, Context, Window};
use model::*;
use uuid::Uuid;

fn same(a: &str, b: &str) -> bool {
    a.trim().eq_ignore_ascii_case(b.trim())
}

impl Tracklet {
    pub(crate) fn open_prefilled(
        &mut self,
        link: &NewIssueLink,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Never over something being written.
        if self.overlay == Overlay::Create {
            self.toast_now(i18n::t(i18n::MAC_APP_FINISH_THE_ISSUE_YOU_ARE_WRITING));
            return cx.notify();
        }
        self.open_create(None, window, cx);
        let l = self.lookup.clone();
        let mut missing: Vec<&str> = vec![];
        let team = link.team.as_deref().map(|key| {
            let found = l.teams.iter().find(|t| same(&t.key, key));
            if found.is_none() {
                missing.push("team");
            }
            found.map(|t| t.id)
        });
        let me = self.me;
        let Some(c) = &mut self.create else { return };
        if let Some(Some(team)) = team {
            c.team = team;
        }
        let team = c.team;
        if let Some(title) = &link.title {
            c.title.update(cx, |i, cx| i.set_text(title, cx));
        }
        if let Some(text) = &link.description {
            c.desc.update(cx, |i, cx| i.set_text(text, cx));
        }
        if let Some(name) = &link.status {
            c.state = l
                .states
                .values()
                .find(|s| s.team == team && same(&s.name, name))
                .map(|s| s.id);
            if c.state.is_none() {
                missing.push("status");
            }
        }
        if let Some(wanted) = &link.priority {
            let found = (0..=4).find(|p| {
                same(wanted, priority_name(*p))
                    || same(wanted, &p.to_string())
                    || (*p == 0 && same(wanted, "none"))
            });
            match found {
                Some(p) => c.priority = p,
                None => missing.push("priority"),
            }
        }
        if let Some(who) = &link.assignee {
            c.assignee = if same(who, "me") {
                Some(me)
            } else {
                l.users
                    .values()
                    .find(|u| same(&u.name, who) || same(&u.email, who))
                    .map(|u| u.id)
            };
            if c.assignee.is_none() {
                missing.push(i18n::t(i18n::MAC_APP_ASSIGNEE));
            }
        }
        if !link.labels.is_empty() {
            c.labels = link
                .labels
                .iter()
                .filter_map(|name| {
                    l.labels
                        .values()
                        .filter(|x| l.label_fits(x.id, team))
                        .find(|x| same(&x.name, name))
                        .map(|x| x.id)
                })
                .collect();
            if c.labels.len() < link.labels.len() {
                missing.push(i18n::t(i18n::MAC_APP_LABELS));
            }
        }
        if let Some(wanted) = &link.project {
            let id = Uuid::parse_str(wanted).ok();
            c.project = l
                .projects
                .iter()
                .find(|p| Some(p.id) == id || same(&p.name, wanted))
                .map(|p| p.id);
            if c.project.is_none() {
                missing.push(i18n::t(i18n::MAC_APP_PROJECT_WORD));
            }
        }
        if !missing.is_empty() {
            let what = missing.join(", ");
            self.toast_now(i18n::fill(i18n::t(i18n::MAC_APP_LEFT_OUT), "what", what));
        }
        cx.notify();
    }

    /// The link that starts an issue like what is on screen.
    pub(crate) fn new_issue_link(&self) -> NewIssueLink {
        let l = &self.lookup;
        let mut link = NewIssueLink::default();
        // Whoever opens the link may be someone else: the person is named, never "me".
        let person = |id: Uuid| l.users.get(&id).map(|u| u.name.clone());
        let mut project = match self.view {
            View::Project(p) => Some(p),
            _ => None,
        };
        let mut team = self.view.team();
        let (mut state, mut priority, mut assignee, mut labels) = (None, None, None, vec![]);
        if let Some(id) = self.context_issue() {
            let row = self
                .sync
                .read(|c| c.pool.get(ModelKind::Issue, id).cloned());
            if let Some(r) = row {
                team = r.id_field("team_id");
                state = r.id_field("state_id");
                priority = Some(r.int("priority")).filter(|p| *p > 0);
                assignee = r.id_field("assignee_id");
                project = r.id_field("project_id");
                labels = r.ids("label_ids").to_vec();
            }
        } else {
            priority = self.filter.priority;
            assignee = self.filter.assignee;
            labels = self.filter.label.into_iter().collect();
        }
        link.team = team.and_then(|t| l.team(t)).map(|t| t.key.clone());
        link.status = state.and_then(|s| l.states.get(&s)).map(|s| s.name.clone());
        link.priority = priority.map(|p| priority_name(p).to_lowercase());
        link.assignee = assignee.and_then(person);
        link.labels = labels
            .iter()
            .filter_map(|x| l.labels.get(x))
            .map(|x| x.name.clone())
            .collect();
        link.project = project
            .and_then(|p| l.projects.iter().find(|x| x.id == p))
            .map(|p| p.name.clone());
        link
    }

    pub(crate) fn copy_new_issue_link(&mut self, cx: &mut Context<Self>) {
        let text = new_issue_link::format(&self.new_issue_link());
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.toast_now(i18n::t(i18n::MAC_APP_LINK_TO_ANEW_ISSUE_LIKE));
        cx.notify();
    }
}
