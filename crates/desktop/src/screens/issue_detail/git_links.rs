//! Code section of the issue detail: the branch each person or agent works on (TRK-208), with a
//! chip read from the links; the pull requests (GitLab's merge requests), branches and commits
//! that name the issue, with their state and a way to open them; and the wording of their activity.
//!
//! Owns: `BranchRow`, `branch_rows`, `GitRow`, `git_rows`, `git_event_text`,
//! `Tracklet::{render_git_links, open_git_link}`.
//! Entry points: `render_git_links` (called from `issue_detail::render_issue_detail`).
//! Depends on: the synced `IssueWorkspace`, `GitLink` and `ExternalLink` rows (written by the
//! server only); `model::workspace_chip`.
//! Not allowed: opening any address that is not a plain `https://` page (GitHub's only on
//! `github.com`).
use super::*;
use crate::i18n;
use gpui::{Div, SharedString, Stateful};
use sync_client::Pool;

/// One link as shown on the open issue.
pub(crate) struct GitRow {
    pub id: Uuid,
    /// `github`, or the connector of an `ExternalLink` (`gitlab`).
    pub provider: String,
    pub kind: i64,
    pub state: i64,
    pub repo: String,
    pub number: i64,
    pub reference: String,
    pub title: String,
    pub url: String,
}

impl GitRow {
    /// `app#12`, the branch name, or a short commit id.
    fn short(&self) -> String {
        let repo = self.repo.rsplit('/').next().unwrap_or(&self.repo);
        match self.kind {
            EXTERNAL_ISSUE if !self.reference.is_empty() => self.reference.clone(),
            EXTERNAL_ISSUE => format!("{repo}#{}", self.number),
            GIT_PULL_REQUEST if self.provider == "gitlab" => format!("{repo}!{}", self.number),
            GIT_PULL_REQUEST => format!("{repo}#{}", self.number),
            GIT_COMMIT => self.reference.chars().take(7).collect(),
            _ => repo.to_string(),
        }
    }

    fn state_label(&self) -> &'static str {
        match (self.kind, self.state) {
            (EXTERNAL_ISSUE, GIT_CLOSED) => i18n::t(i18n::MAC_ISSUES_RESOLVED),
            (EXTERNAL_ISSUE, _) => i18n::t(i18n::MAC_ISSUES_UNRESOLVED),
            (GIT_PULL_REQUEST, GIT_DRAFT) => i18n::t(i18n::MAC_ISSUES_DRAFT),
            (GIT_PULL_REQUEST, GIT_MERGED) => i18n::t(i18n::MAC_ISSUES_MERGED),
            (GIT_PULL_REQUEST, GIT_CLOSED) => i18n::t(i18n::MAC_ISSUES_CLOSED),
            (GIT_PULL_REQUEST, _) => i18n::t(i18n::MAC_ISSUES_OPEN),
            (GIT_COMMIT, GIT_MERGED) => i18n::t(i18n::MAC_ISSUES_MERGED),
            (GIT_COMMIT, _) => i18n::t(i18n::MAC_ISSUES_PUSHED),
            _ => i18n::t(i18n::MAC_ISSUES_BRANCH),
        }
    }

    fn icon(&self) -> &'static str {
        match (self.kind, self.state) {
            (EXTERNAL_ISSUE, _) => "triangle-alert",
            (GIT_PULL_REQUEST, GIT_DRAFT) => "git-pull-request-draft",
            (GIT_PULL_REQUEST, GIT_MERGED) => "git-merge",
            (GIT_PULL_REQUEST, GIT_CLOSED) => "git-pull-request-closed",
            (GIT_PULL_REQUEST, _) => "git-pull-request",
            (GIT_COMMIT, _) => "git-commit-horizontal",
            _ => "git-branch",
        }
    }

    fn tone(&self, t: &Theme) -> Hsla {
        match (self.kind, self.state) {
            (EXTERNAL_ISSUE, GIT_CLOSED) => t.colors.accent,
            (EXTERNAL_ISSUE, _) => t.colors.danger,
            (_, GIT_MERGED) => t.colors.accent,
            (_, GIT_CLOSED) => t.colors.danger,
            (GIT_PULL_REQUEST, GIT_OPEN) => t.colors.ok,
            _ => t.colors.text_tertiary,
        }
    }
}

/// The branch one person or agent works on for the issue.
pub(crate) struct BranchRow {
    pub id: Uuid,
    pub branch: String,
    pub repo: String,
    /// Who works there, and whether they are an agent.
    pub by: String,
    pub agent: bool,
    pub chip: Chip,
    /// The provider and address of the link that decided the chip, if one did.
    pub link: Option<(String, String)>,
}

impl BranchRow {
    fn tone(&self, t: &Theme) -> Hsla {
        match self.chip {
            Chip::Open { .. } => t.colors.ok,
            Chip::Merged => t.colors.accent,
            Chip::Closed => t.colors.danger,
            _ => t.colors.text_tertiary,
        }
    }

    fn icon(&self) -> &'static str {
        match self.chip {
            Chip::Open { .. } => "git-pull-request",
            Chip::Draft { .. } => "git-pull-request-draft",
            Chip::Merged => "git-merge",
            Chip::Closed => "git-pull-request-closed",
            _ => "git-branch",
        }
    }
}

/// The branches worked on for `issue`, newest change first, each with its chip.
pub(crate) fn branch_rows(pool: &Pool, issue: Uuid, l: &Lookup) -> Vec<BranchRow> {
    let links: Vec<&Row> = pool
        .by_index(ModelKind::GitLink, "issue_id", issue)
        .chain(pool.by_index(ModelKind::ExternalLink, "issue_id", issue))
        .collect();
    let mut rows: Vec<(i64, BranchRow)> = pool
        .by_index(ModelKind::IssueWorkspace, "issue_id", issue)
        .map(|w| {
            let (chip, link) = workspace_chip(w, &links);
            let user = w.id_field("user_id").unwrap_or_default();
            let row = BranchRow {
                id: w.id,
                branch: w.str("branch").to_string(),
                repo: w.str("repo").to_string(),
                by: l.user_name(user),
                agent: l.users.get(&user).is_some_and(|u| u.is_agent),
                chip,
                link: link.map(|r| {
                    let provider = match r.model {
                        ModelKind::GitLink => "github".to_string(),
                        _ => r.str("provider").to_string(),
                    };
                    (provider, r.str("url").to_string())
                }),
            };
            (w.int("updated_at"), row)
        })
        .collect();
    rows.sort_by_key(|(at, r)| (std::cmp::Reverse(*at), r.id));
    rows.into_iter().map(|(_, r)| r).collect()
}

/// The links of `issue`: pull requests first (newest on top), then branches that have no pull
/// request yet, then commits. A branch someone works on shows in its own row instead (`worked`).
pub(crate) fn git_rows(pool: &Pool, issue: Uuid, worked: &[BranchRow]) -> Vec<GitRow> {
    let github = pool.by_index(ModelKind::GitLink, "issue_id", issue);
    let others = pool.by_index(ModelKind::ExternalLink, "issue_id", issue);
    let mut rows: Vec<(i64, GitRow)> = github
        .chain(others)
        .map(|r| {
            let row = GitRow {
                id: r.id,
                provider: match r.model {
                    ModelKind::GitLink => "github".to_string(),
                    _ => r.str("provider").to_string(),
                },
                kind: r.int("kind"),
                state: r.int("state"),
                repo: r.str("repo").to_string(),
                number: r.int("number"),
                reference: r.str("reference").to_string(),
                title: r.str("title").to_string(),
                url: r.str("url").to_string(),
            };
            (r.int("created_at"), row)
        })
        .collect();
    let pulled: Vec<(String, String, String)> = rows
        .iter()
        .filter(|(_, r)| r.kind == GIT_PULL_REQUEST)
        .map(|(_, r)| (r.provider.clone(), r.repo.clone(), r.reference.clone()))
        .collect();
    rows.retain(|(_, r)| {
        r.kind != GIT_BRANCH
            || !worked.iter().any(|w| {
                w.branch == r.reference
                    && (w.repo.is_empty() || w.repo.eq_ignore_ascii_case(&r.repo))
            }) && !pulled
                .iter()
                .any(|(p, a, b)| *p == r.provider && *a == r.repo && *b == r.reference)
    });
    let order = |kind: i64| match kind {
        GIT_PULL_REQUEST => 0,
        GIT_BRANCH => 1,
        _ => 2,
    };
    rows.sort_by_key(|(at, r)| (order(r.kind), std::cmp::Reverse((*at, r.number)), r.id));
    rows.into_iter().map(|(_, r)| r).collect()
}

/// The picture in front of an activity line: a connector's mark (`github`, `gitlab`), else the
/// actor's avatar.
pub(crate) fn actor_lead(mark: Option<&str>, name: &str, agent: bool, tint: Hsla) -> AnyElement {
    match mark {
        Some(mark) => icon(mark, 16., tint).into_any_element(),
        None => avatar(name, agent, 16.).into_any_element(),
    }
}

/// The name a provider's links are shown under.
fn provider_name(provider: &str) -> &'static str {
    match provider {
        "github" => "GitHub",
        "gitlab" => "GitLab",
        _ => i18n::t(i18n::MAC_ISSUES_THE_PROVIDER),
    }
}

/// Whether `next`, `after` ms later, reads on in the line of `actor`: the same person within five
/// seconds. GitHub's lines are long, so each keeps its own.
pub(crate) fn reads_on(actor: Uuid, next: &Ev, github: Uuid, after: i64) -> bool {
    actor == next.actor && actor != github && after <= 5_000
}

/// What an activity entry about a link says: `event` as the server recorded it, `link` its label.
pub(crate) fn git_event_text(event: Option<&str>, link: Option<&str>) -> String {
    let link = link.unwrap_or_default();
    match event.unwrap_or_default() {
        "merged" if link.starts_with("commit ") => {
            i18n::fill(i18n::t(i18n::MAC_ISSUES_SAW_DEFAULT), "link", link)
        }
        "merged" => i18n::fill(i18n::t(i18n::MAC_ISSUES_SAW_MERGED), "link", link),
        "closed" => i18n::fill(i18n::t(i18n::MAC_ISSUES_SAW_CLOSED), "link", link),
        "reopened" => i18n::fill(i18n::t(i18n::MAC_ISSUES_SAW_REOPENED), "link", link),
        "ready" => i18n::fill(i18n::t(i18n::MAC_ISSUES_SAW_READY), "link", link),
        "draft" => i18n::fill(i18n::t(i18n::MAC_ISSUES_SAW_DRAFT), "link", link),
        _ => i18n::fill(i18n::t(i18n::MAC_ISSUES_LINKED), "link", link),
    }
}

impl Tracklet {
    /// Open a GitHub link in the browser: only a plain `https://github.com` page.
    pub(crate) fn open_git_link(&mut self, url: &str, cx: &mut Context<Self>) {
        self.open_code_link("github", url, cx);
    }

    /// Open a link of `provider` in the browser. Rows come from the server, which builds GitHub's
    /// on `github.com` and others' as plain `https://` addresses of the connector's instance;
    /// anything else is refused here too.
    pub(crate) fn open_code_link(&mut self, provider: &str, url: &str, cx: &mut Context<Self>) {
        let plain = match provider {
            "github" => is_github_url(url),
            _ => is_external_url(url),
        };
        if plain {
            cx.open_url(url);
        } else {
            self.toasts.push((
                i18n::t(i18n::MAC_ISSUES_NOT_PLAIN_ADDRESS).into(),
                web_time::Instant::now(),
            ));
            cx.notify();
        }
    }

    /// The code block: the branches worked on, then the links (empty when there is neither).
    pub(crate) fn render_git_links(
        &self,
        rows: Vec<GitRow>,
        branches: Vec<BranchRow>,
        cx: &mut Context<Self>,
    ) -> Div {
        let t = theme(cx);
        if rows.is_empty() && branches.is_empty() {
            return div();
        }
        // Named after its provider when there is one; i18n::t(i18n::MAC_ISSUES_CODE) when GitHub and GitLab both link, or
        // when someone's own branch shows.
        let one = branches.is_empty() && rows.iter().all(|r| r.provider == rows[0].provider);
        let (mark, title) = match rows.first().map(|r| r.provider.as_str()) {
            Some(p @ ("github" | "gitlab")) if one => (p, provider_name(p)),
            _ => ("git-merge", i18n::t(i18n::MAC_ISSUES_CODE)),
        };
        let count = rows.len() + branches.len();
        let header = div()
            .mt(px(10.))
            .h(px(36.))
            .px(px(8.))
            .flex()
            .items_center()
            .gap(px(8.))
            .border_b_1()
            .border_color(t.colors.border_subtle)
            .text_size(t.text.small)
            .font_weight(FontWeight(500.))
            .text_color(t.colors.text_tertiary)
            .child(icon(mark, 12., t.colors.text_quaternary))
            .child(title)
            .child(
                div()
                    .text_color(t.colors.text_quaternary)
                    .child(count.to_string()),
            );
        let worked: Vec<AnyElement> = branches
            .into_iter()
            .enumerate()
            .map(|(i, b)| self.render_branch_row(i, b, cx).into_any_element())
            .collect();
        let list = rows.into_iter().enumerate().map(|(i, r)| {
            let group: SharedString = format!("git-{i}").into();
            let (url, copied) = (r.url.clone(), r.url.clone());
            let provider = r.provider.clone();
            let tone = r.tone(&t);
            let tip: SharedString = i18n::fill(
                &i18n::fill(
                    i18n::t(i18n::MAC_ISSUES_OPEN_ON_REPO),
                    "provider",
                    provider_name(&r.provider),
                ),
                "repo",
                &r.repo,
            )
            .into();
            let copied_words = i18n::fill(
                i18n::t(i18n::MAC_ISSUES_LINK_COPIED),
                "provider",
                provider_name(&r.provider),
            );
            div()
                .id(("git-row", i))
                .pressable(r.title.clone())
                .group(group.clone())
                .when(ui::probes_enabled(), |d| {
                    d.child(ui::probe(format!("git-row-{i}")))
                })
                .h(px(metrics::SUB_ROW_H))
                .pl(px(8.))
                .pr(px(8.))
                .flex()
                .items_center()
                .gap(px(10.))
                .rounded_full()
                .cursor_pointer()
                .hover_bg(t.colors.row_hover, t.radii.pill)
                .focusable()
                .focus_visible(|s| s.bg(t.colors.row_hover))
                .tooltip_with_shortcut(tip, None)
                .text_size(t.text.body)
                .text_color(t.colors.text)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.open_code_link(&provider, &url, cx)
                }))
                .child(icon(r.icon(), 14., tone))
                .child(
                    div()
                        .flex_none()
                        .max_w(px(180.))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(t.text.small)
                        .text_color(t.colors.text_secondary)
                        .font_family(ui::FONT_MONO)
                        .child(r.short()),
                )
                .child(
                    ui::truncate_with_tooltip(
                        ("git-title", r.id.as_u128() as usize),
                        r.title.clone(),
                        t.text.body,
                    )
                    .flex_1()
                    .font_weight(FontWeight(500.)),
                )
                .child(
                    icon_btn(("git-copy", i), "copy", cx)
                        .when(ui::probes_enabled(), |d| {
                            d.child(ui::probe(format!("git-copy-{i}")))
                        })
                        .opacity(0.)
                        .group_hover(group, |s| s.opacity(1.))
                        .tooltip_with_shortcut(i18n::t(i18n::MAC_ISSUES_COPY_LINK), None)
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            cx.stop_propagation();
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(copied.clone()));
                            this.settings_toast(copied_words.clone());
                            cx.notify();
                        })),
                )
                .child(
                    div()
                        .flex_none()
                        .w(px(64.))
                        .h(px(20.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .border_1()
                        .border_color(t.colors.border)
                        .text_size(t.text.small)
                        .text_color(tone)
                        .child(r.state_label()),
                )
        });
        div().child(header).child(
            div()
                .mt(px(3.))
                .flex()
                .flex_col()
                .children(worked)
                .children(list),
        )
    }

    /// One branch someone works on: its name, who, and its chip. A click opens the pull request
    /// (or branch) that decided the chip, else copies the name.
    fn render_branch_row(&self, i: usize, b: BranchRow, cx: &mut Context<Self>) -> Stateful<Div> {
        let t = theme(cx);
        let group: SharedString = format!("branch-{i}").into();
        let tone = b.tone(&t);
        let (name, copied) = (b.branch.clone(), b.branch.clone());
        let tip: SharedString = match &b.link {
            Some((provider, _)) => i18n::fill(
                i18n::t(i18n::MAC_ISSUES_OPEN_ON),
                "provider",
                provider_name(provider),
            )
            .into(),
            None => i18n::t(i18n::MAC_ISSUES_COPY_BRANCH_NAME).into(),
        };
        let link = b.link.clone();
        let by: SharedString = if b.repo.is_empty() {
            b.by.clone().into()
        } else {
            format!("{} · {}", b.by, b.repo).into()
        };
        div()
            .id(("branch-row", i))
            .pressable(i18n::fill(
                i18n::t(i18n::MAC_ISSUES_BRANCH_NAMED),
                "name",
                &b.branch,
            ))
            .group(group.clone())
            .when(ui::probes_enabled(), |d| {
                d.child(ui::probe(format!("branch-row-{i}")))
            })
            .h(px(metrics::SUB_ROW_H))
            .pl(px(8.))
            .pr(px(8.))
            .flex()
            .items_center()
            .gap(px(10.))
            .rounded_full()
            .cursor_pointer()
            .hover_bg(t.colors.row_hover, t.radii.pill)
            .focusable()
            .focus_visible(|s| s.bg(t.colors.row_hover))
            .tooltip_with_shortcut(tip, None)
            .text_size(t.text.body)
            .text_color(t.colors.text)
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| match &link {
                Some((provider, url)) => this.open_code_link(provider, url, cx),
                None => {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(name.clone()));
                    this.settings_toast(i18n::t(i18n::MAC_ISSUES_BRANCH_NAME_COPIED).to_string());
                    cx.notify();
                }
            }))
            .child(icon(b.icon(), 14., tone))
            .child(
                div()
                    .flex_none()
                    .max_w(px(240.))
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(t.text.small)
                    .text_color(t.colors.text_secondary)
                    .font_family(ui::FONT_MONO)
                    .child(b.branch.clone()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(avatar(&b.by, b.agent, 16.))
                    .child(
                        ui::truncate_with_tooltip(
                            ("branch-by", b.id.as_u128() as usize),
                            by,
                            t.text.body,
                        )
                        .flex_1()
                        .text_color(t.colors.text_secondary),
                    ),
            )
            .child(
                icon_btn(("branch-copy", i), "copy", cx)
                    .when(ui::probes_enabled(), |d| {
                        d.child(ui::probe(format!("branch-copy-{i}")))
                    })
                    .opacity(0.)
                    .group_hover(group, |s| s.opacity(1.))
                    .tooltip_with_shortcut(i18n::t(i18n::MAC_ISSUES_COPY_BRANCH_NAME), None)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(copied.clone()));
                        this.settings_toast(
                            i18n::t(i18n::MAC_ISSUES_BRANCH_NAME_COPIED).to_string(),
                        );
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .flex_none()
                    .px(px(8.))
                    .min_w(px(64.))
                    .h(px(20.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .border_1()
                    .border_color(t.colors.border)
                    .text_size(t.text.small)
                    .text_color(tone)
                    .when(ui::probes_enabled(), |d| {
                        d.child(ui::probe(format!("branch-chip-{i}-{}", b.chip.code())))
                    })
                    .child(b.chip.label()),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn activity_reads_as_a_sentence() {
        let say = |event, link| git_event_text(Some(event), Some(link));
        assert_eq!(
            say("linked", "pull request a/b#1"),
            "linked pull request a/b#1"
        );
        assert_eq!(
            say("merged", "commit abc1234 in a/b"),
            "saw commit abc1234 in a/b reach the default branch"
        );
        assert_eq!(
            say("ready", "pull request a/b#1"),
            "saw pull request a/b#1 marked ready for review"
        );
    }
}
