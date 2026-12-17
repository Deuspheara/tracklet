//! Deep links and copy actions: `tracklet://issue/ENG-12`, open link from clipboard, copy link / branch.
//!
//! Owns: `impl Tracklet` methods `open_deep_link`, `find_link_target`, `open_destination`,
//! `open_link_from_clipboard`, `link_for_current`, `copy_link`, `copy_comment_link`,
//! `copy_git_branch`, `accept_invitation`. Parsing/formatting is pure and lives in `services::deep_link`.
//! Depends on: `open.rs` (invitation prompt), `copy.rs` (branch name pattern), palette `Open`
//! command (issue navigation).
//! Not allowed: rendering.
use crate::app::{Destination, PaletteCmd, RevealSource, Tracklet};
use crate::data::{Lookup, View};
use crate::i18n;
use crate::services::deep_link::{self, DeepLink, ListPage};
use gpui::{ClipboardItem, Context, Window};
use model::ModelKind;
use uuid::Uuid;
use web_time::Instant;

/// The team with this key (any case).
fn team_by_key(l: &Lookup, key: &str) -> Option<Uuid> {
    l.teams
        .iter()
        .find(|t| t.key.eq_ignore_ascii_case(key))
        .map(|t| t.id)
}

impl Tracklet {
    pub(in crate::app) fn toast_now(&mut self, msg: impl Into<String>) {
        self.toasts.push((msg.into(), Instant::now()));
    }

    /// An emailed sign-in link while signed in: nothing changes (it could be someone else's).
    pub(in crate::app) fn refuse_sign_in_link(&mut self, cx: &mut Context<Self>) {
        self.toast_now(i18n::t(i18n::MAC_SHELL_YOU_ARE_ALREADY_SIGNED_IN_LOG));
        cx.notify();
    }

    /// Resolve a deep link and go there; an invitation only opens its confirmation. False (with a
    /// toast) when the link cannot be opened.
    pub fn open_deep_link(
        &mut self,
        url: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(link) = deep_link::parse(url) else {
            self.toast_now(i18n::t(i18n::MAC_SHELL_THAT_IS_NOT_ATRACKLET_LINK));
            cx.notify();
            return false;
        };
        if let DeepLink::Invite(code) = link {
            self.prompt_invite(code, cx);
            return true;
        }
        if let DeepLink::SignIn(_) | DeepLink::SignInGrant(_) = link {
            self.refuse_sign_in_link(cx);
            return false;
        }
        match self.find_link_target(&link) {
            Some(d) => {
                self.open_destination(d.clone(), window, cx);
                if let (Destination::Issue(issue), Some(comment)) = (d, deep_link::comment_of(url))
                {
                    self.reveal(issue, RevealSource::Comment(comment), cx);
                }
                true
            }
            None => {
                self.toast_now(i18n::t(i18n::MAC_SHELL_COULD_NOT_FIND_WHAT_THAT_LINK));
                cx.notify();
                false
            }
        }
    }

    /// What `link` points to in the local data, if it is there. Invitations point nowhere.
    pub fn find_link_target(&self, link: &DeepLink) -> Option<Destination> {
        let l = &self.lookup;
        let by_id_or_name = |s: &str, items: Vec<(Uuid, String)>| {
            let id = deep_link::parse_uuid(s);
            items
                .iter()
                .find(|(i, n)| Some(*i) == id || n.eq_ignore_ascii_case(s))
                .map(|(i, _)| *i)
        };
        let page = match link {
            DeepLink::Issue(ident) => {
                return self
                    .sync
                    .read(|c| {
                        c.pool
                            .all(ModelKind::Issue)
                            .find(|r| l.identifier(r).eq_ignore_ascii_case(ident))
                            .map(|r| r.id)
                    })
                    .map(Destination::Issue);
            }
            DeepLink::Project(s) => by_id_or_name(
                s,
                l.projects.iter().map(|p| (p.id, p.name.clone())).collect(),
            )
            .map(View::Project),
            DeepLink::Initiative(s) => by_id_or_name(
                s,
                l.initiatives
                    .iter()
                    .map(|i| (i.id, i.name.clone()))
                    .collect(),
            )
            .map(View::Initiative),
            DeepLink::Initiatives => Some(View::Initiatives),
            DeepLink::View(s) => {
                by_id_or_name(s, l.views.iter().map(|v| (v.0, v.1.clone())).collect())
                    .map(View::Saved)
            }
            DeepLink::Cycle(s) => {
                by_id_or_name(s, l.cycles.iter().map(|c| (c.id, c.name.clone())).collect())
                    .map(View::Cycle)
            }
            DeepLink::Team(k) => team_by_key(l, k).map(|t| self.team_issues_view(t)),
            DeepLink::TeamPage(page, k) => team_by_key(l, k).map(|t| match page {
                ListPage::Projects => View::TeamProjects(t),
                ListPage::Cycles => View::TeamCycles(t),
                ListPage::Views => View::TeamViews(t),
            }),
            DeepLink::Page(page) => Some(match page {
                ListPage::Projects => View::Projects,
                ListPage::Cycles => View::Cycles,
                ListPage::Views => View::Views,
            }),
            // Waits until there is a team to file in.
            DeepLink::NewIssue(link) => {
                return (!l.teams.is_empty()).then(|| Destination::Compose(link.clone()));
            }
            DeepLink::Invite(_) | DeepLink::SignIn(_) | DeepLink::SignInGrant(_) => None,
        };
        page.map(Destination::Page)
    }

    /// Show a page or an issue. An issue that is already open stays as it is (drafts survive).
    pub fn open_destination(
        &mut self,
        d: Destination,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match d {
            Destination::Page(v) => self.set_view(v, window, cx),
            Destination::Compose(link) => self.open_prefilled(&link, window, cx),
            Destination::Issue(id) => {
                if self.detail.as_ref().is_some_and(|d| d.id == id) {
                    return;
                }
                // Flush the pending edits of the issue being left.
                if self.detail.is_some() {
                    self.close_detail(window, cx);
                }
                self.run_cmd(PaletteCmd::Open(id), window, cx);
            }
        }
    }

    /// `tracklet://invite/<code>`, once confirmed: join with the signed-in account (it must be the
    /// invited address), then switch to that workspace.
    pub fn accept_invitation(&mut self, code: String, cx: &mut Context<Self>) {
        let fut = crate::api_client::ApiClient::from_sync(&self.sync).accept_invitation(code);
        self.toast_now(i18n::t(i18n::MAC_SHELL_ACCEPTING_THE_INVITATION));
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = fut.await;
            let _ = this.update(cx, |t, cx| {
                match res {
                    Ok(ws) => {
                        t.toast_now(i18n::t(i18n::MAC_SHELL_INVITATION_ACCEPTED));
                        t.refresh_workspaces(cx);
                        t.switch_workspace(ws, cx);
                    }
                    Err(e) => t.toast_now(i18n::fill(
                        i18n::t(i18n::MAC_SHELL_INVITE_FAILED),
                        "error",
                        e,
                    )),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Palette: "Open link from clipboard".
    pub fn open_link_from_clipboard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = cx.read_from_clipboard().and_then(|c| c.text());
        match text {
            Some(t) => {
                self.open_deep_link(&crate::platform::incoming_link(&t), window, cx);
            }
            None => {
                self.toast_now(i18n::t(i18n::MAC_SHELL_THE_CLIPBOARD_HAS_NO_LINK));
                cx.notify();
            }
        }
    }

    /// The issue an action applies to: the open issue, else the cursor row.
    pub fn context_issue(&self) -> Option<Uuid> {
        self.detail.as_ref().map(|d| d.id).or_else(|| {
            (!matches!(self.view, View::Inbox))
                .then(|| self.current_id())
                .flatten()
        })
    }

    /// Deep link of what is showing: the open issue, else the project / view / cycle / team.
    pub fn link_for_current(&self) -> Option<String> {
        let l = &self.lookup;
        let team_page = |page, t| Some(DeepLink::TeamPage(page, l.team(t)?.key.clone()));
        let link = if let Some(id) = self.context_issue().filter(|_| self.detail.is_some()) {
            DeepLink::Issue(self.identifier_of(id))
        } else {
            match &self.view {
                View::Project(p) => DeepLink::Project(p.to_string()),
                View::Saved(v) => DeepLink::View(v.to_string()),
                View::Initiative(i) => DeepLink::Initiative(i.to_string()),
                View::Initiatives => DeepLink::Initiatives,
                View::Cycle(c) => DeepLink::Cycle(c.to_string()),
                View::Team(t) | View::Board(t) => DeepLink::Team(l.team(*t)?.key.clone()),
                View::TeamProjects(t) => team_page(ListPage::Projects, *t)?,
                View::TeamCycles(t) => team_page(ListPage::Cycles, *t)?,
                View::TeamViews(t) => team_page(ListPage::Views, *t)?,
                View::Projects => DeepLink::Page(ListPage::Projects),
                View::Cycles => DeepLink::Page(ListPage::Cycles),
                View::Views => DeepLink::Page(ListPage::Views),
                _ => DeepLink::Issue(self.identifier_of(self.context_issue()?)),
            }
        };
        Some(crate::platform::share_link(deep_link::format_link(&link)))
    }

    /// Copy the `tracklet://` link of the current page or issue.
    pub fn copy_link(&mut self, cx: &mut Context<Self>) {
        match self.link_for_current() {
            Some(l) => {
                cx.write_to_clipboard(ClipboardItem::new_string(l));
                self.toast_now(i18n::t(i18n::MAC_SHELL_LINK_COPIED_TO_CLIPBOARD));
            }
            None => self.toast_now(i18n::t(i18n::MAC_SHELL_NOTHING_TO_LINK_TO_HERE)),
        }
        cx.notify();
    }

    /// Copy the `tracklet://` link of an initiative (from its menus).
    pub fn copy_initiative_link(&mut self, id: Uuid, cx: &mut Context<Self>) {
        let link = crate::platform::share_link(deep_link::format_link(&DeepLink::Initiative(
            id.to_string(),
        )));
        cx.write_to_clipboard(ClipboardItem::new_string(link));
        self.toast_now(i18n::t(i18n::MAC_SHELL_LINK_COPIED_TO_CLIPBOARD));
        cx.notify();
    }

    /// Copy the `tracklet://` link that opens the issue at comment `comment`.
    pub fn copy_comment_link(&mut self, comment: Uuid, cx: &mut Context<Self>) {
        let issue = self.sync.read(|c| {
            c.pool
                .get(ModelKind::Comment, comment)
                .and_then(|r| r.id_field("issue_id"))
        });
        let Some(issue) = issue else { return };
        let link = crate::platform::share_link(deep_link::format_comment_link(
            &self.identifier_of(issue),
            comment,
        ));
        cx.write_to_clipboard(ClipboardItem::new_string(link));
        self.toast_now(i18n::t(i18n::MAC_SHELL_COMMENT_LINK_COPIED_TO_CLIPBOARD));
        cx.notify();
    }

    /// Copy the git branch name of the open / focused issue.
    pub fn copy_git_branch(&mut self, cx: &mut Context<Self>) {
        match self.context_issue() {
            Some(id) => self.copy_issue_field(id, crate::app::CopyField::Branch, cx),
            None => {
                self.toast_now(i18n::t(i18n::MAC_SHELL_OPEN_OR_FOCUS_AN_ISSUE_FIRST));
                cx.notify();
            }
        }
    }
}
