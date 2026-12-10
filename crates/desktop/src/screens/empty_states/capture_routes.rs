//! Capture-only routes for the empty / offline / search / help states (`just capture --route ...`).
//!
//! Owns: `states_capture`.
//! Entry points: `Tracklet::states_capture` (called by the capture harness).
//! Depends on: `connection::ConnState`, `search::SearchTab`.
use super::*;
use crate::screens::search::SearchTab;

impl Tracklet {
    /// `--route search|search-*|help|help-main|states-empty-*|offline*`. Returns true when handled.
    pub(crate) fn states_capture(
        &mut self,
        route: &str,
        state: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        use sync_client::Conn;
        let recents = || vec!["implement".to_string(), "6178461341".to_string()];
        let team = self.lookup.teams.first().map(|t| t.id);
        let set_status = |t: &mut Self, conn, pending, reconnects| {
            t.status = sync_client::runtime::Status {
                conn: Some(conn),
                pending,
                reconnects,
                ..Default::default()
            };
        };
        match route {
            "search" | "search-recent" | "search-empty" | "search-none" | "help" | "help-main" => {
                let kind = if route == "search" {
                    state.unwrap_or("results")
                } else {
                    route.trim_start_matches("search-")
                };
                self.open_search(window, cx);
                self.search.recent = if kind == "empty" { vec![] } else { recents() };
                let (q, tab) = match kind {
                    "results" => ("implement", SearchTab::All),
                    "none" => ("6178461341", SearchTab::All),
                    "ops" => ("assignee:me status:todo", SearchTab::Issues),
                    "projects" => ("sync", SearchTab::Projects),
                    "comments" => ("outbox", SearchTab::All),
                    "documents" => ("rollout", SearchTab::Documents),
                    _ => ("", SearchTab::All),
                };
                self.search.tab = tab;
                self.search.input.update(cx, |i, cx| i.set_text(q, cx));
                self.search_run(cx);
                match route {
                    "help" => self.open_help(HelpPage::Shortcuts, window, cx),
                    "help-main" => self.open_help(HelpPage::Help, window, cx),
                    _ => {}
                }
                true
            }
            "states-empty" => {
                let which = state.unwrap_or("all");
                match which {
                    "inbox" => self.set_view(View::Inbox, window, cx),
                    "my" => self.set_view(View::MyIssues, window, cx),
                    "my-created" => {
                        self.set_view(View::MyIssues, window, cx);
                        self.set_my_tab(MyTab::Created, cx);
                    }
                    "projects" => self.set_view(View::Projects, window, cx),
                    "cycles" => self.set_view(View::Cycles, window, cx),
                    "board" => {
                        if let Some(t) = team {
                            self.set_view(View::Board(t), window, cx)
                        }
                    }
                    "search" => {
                        self.open_search(window, cx);
                        self.search
                            .input
                            .update(cx, |i, cx| i.set_text("kerning", cx));
                        self.search_run(cx);
                    }
                    other => {
                        if let Some(t) = team {
                            self.set_view(View::Team(t), window, cx);
                        }
                        match other {
                            "active" => {
                                self.apply_filter(|f, _| f.kinds = [1, 2].into_iter().collect(), cx)
                            }
                            "backlog" => {
                                self.apply_filter(|f, _| f.kinds = [0].into_iter().collect(), cx)
                            }
                            "filtered" => self.apply_filter(|f, _| f.unassigned = true, cx),
                            _ => {}
                        }
                    }
                }
                true
            }
            "offline" => {
                if let Some(t) = team {
                    self.set_view(View::Team(t), window, cx);
                }
                match state.unwrap_or("offline") {
                    "reconnecting" => set_status(self, Conn::Handshaking, 3, 2),
                    "syncing" => set_status(self, Conn::Live, 7, 0),
                    "synced" => set_status(self, Conn::Live, 0, 0),
                    _ => set_status(self, Conn::Disconnected, 3, 0),
                }
                true
            }
            _ => false,
        }
    }
}
