//! The history of an issue's description (TRK-209): one activity entry per kept version ("edited
//! the description +12 −3"), the dialog that shows what that version changed (`model::text_diff`),
//! and an admin's delete of one version.
//!
//! Owns: `Tracklet::{description_acts, open_description_version, render_description_version_dialog,
//! delete_description_version}`.
//! Entry points: `description_acts` (from `collect_issue_data`); the dialog is hosted by the
//! project dialog layer (`Dlg::DescriptionVersion`).
//! Depends on: `data::description_versions`. Not allowed: writing a version (the server does);
//! deleting one unless an admin (the server refuses a member too).
use super::activity::ago_long;
use super::git_links::actor_lead;
use super::*;
use crate::data::{DescVersion, description_versions};
use crate::i18n;
use crate::screens::projects::Dlg;
use model::text_diff::{Change, hunks};

/// Lines of unchanged text shown around each change.
const CONTEXT: usize = 3;

/// "+12 −3", or only the side that changed.
fn change_words(added: usize, removed: usize) -> (Option<String>, Option<String>) {
    (
        (added > 0 || removed == 0).then(|| format!("+{added}")),
        (removed > 0).then(|| format!("−{removed}")),
    )
}

impl Tracklet {
    /// One activity entry per version of `issue`'s description that is an edit.
    pub(crate) fn description_acts(
        &self,
        pool: &sync_client::Pool,
        issue: Uuid,
        l: &Lookup,
        t: &Theme,
        cx: &mut Context<Self>,
    ) -> Vec<Act> {
        description_versions(pool, issue)
            .into_iter()
            .enumerate()
            .map(|(i, v)| {
                let name = l.user_name(v.author);
                let agent = l.users.get(&v.author).is_some_and(|u| u.is_agent);
                let lead = actor_lead(None, &name, agent, t.colors.text_tertiary);
                let (plus, minus) = change_words(v.added, v.removed);
                let version = v.id;
                let what = div()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .child(i18n::t(i18n::MAC_ISSUES_EDITED_THE_DESCRIPTION))
                    .child(
                        div()
                            .id(("desc-version", i))
                            .pressable(i18n::fill(
                                &i18n::fill(
                                    i18n::t(i18n::MAC_ISSUES_SHOW_CHANGE_LINES),
                                    "added",
                                    v.added,
                                ),
                                "removed",
                                v.removed,
                            ))
                            .when(ui::probes_enabled(), |d| {
                                d.child(ui::probe(format!("desc-version-{i}")))
                            })
                            .px(px(4.))
                            .flex()
                            .gap(px(4.))
                            .rounded(t.radii.sm)
                            .cursor_pointer()
                            .hover_bg(t.colors.row_hover, t.radii.sm)
                            .tooltip_with_shortcut(i18n::t(i18n::MAC_ISSUES_SHOW_THE_CHANGE), None)
                            .children(plus.map(|p| div().text_color(t.colors.ok).child(p)))
                            .children(minus.map(|m| div().text_color(t.colors.danger).child(m)))
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                this.open_description_version(issue, version, cx)
                            })),
                    )
                    .into_any_element();
                Act {
                    at: v.at,
                    el: None,
                    ev: Some(Ev {
                        actor: v.author,
                        name: if agent {
                            format!("{name} (agent)")
                        } else {
                            name
                        },
                        lead,
                        what,
                    }),
                }
            })
            .collect()
    }

    /// Show what `version` of `issue`'s description changed.
    pub(crate) fn open_description_version(
        &mut self,
        issue: Uuid,
        version: Uuid,
        cx: &mut Context<Self>,
    ) {
        self.proj.error = None;
        self.proj.dlg = Some(Dlg::DescriptionVersion {
            issue,
            version,
            deleting: false,
        });
        cx.notify();
    }

    /// Delete one version for everyone (admins only; the server checks it too).
    pub(crate) fn delete_description_version(&mut self, version: Uuid, cx: &mut Context<Self>) {
        if self.settings_my_role() < ROLE_ADMIN {
            return;
        }
        let gone = protocol::Op::Delete {
            model: ModelKind::IssueDescriptionVersion,
            id: version,
        };
        self.mutate(vec![gone], cx);
        self.close_project_dialog(cx);
        self.settings_toast(i18n::t(i18n::MAC_ISSUES_VERSION_DELETED));
        cx.notify();
    }

    /// The dialog: who changed the description and when, then each change with the lines around
    /// it; an admin may delete the version, after a second click.
    pub(crate) fn render_description_version_dialog(
        &mut self,
        issue: Uuid,
        version: Uuid,
        deleting: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let v: Option<DescVersion> = self.sync.read(|c| {
            description_versions(&c.pool, issue)
                .into_iter()
                .find(|v| v.id == version)
        });
        let admin = self.settings_my_role() >= ROLE_ADMIN;
        let card = dialog_card(
            640.,
            i18n::t(i18n::MAC_ISSUES_DESCRIPTION_CHANGE),
            self.dlg_close_button(cx),
            cx,
        );
        let Some(v) = v else {
            return card
                .child(
                    div()
                        .p(px(20.))
                        .pt(px(6.))
                        .text_size(t.text.body)
                        .text_color(t.colors.text_tertiary)
                        .child(i18n::t(i18n::MAC_ISSUES_THIS_VERSION_IS_NO_LONGER_KEPT)),
                )
                .into_any_element();
        };
        let name = self.lookup.user_name(v.author);
        let agent = self.lookup.users.get(&v.author).is_some_and(|u| u.is_agent);
        let (plus, minus) = change_words(v.added, v.removed);
        let byline = div()
            .flex()
            .items_center()
            .gap(px(6.))
            .text_size(t.text.small)
            .text_color(t.colors.text_tertiary)
            .child(avatar(&name, agent, 16.))
            .child(div().text_color(t.colors.text).child(name))
            .child(i18n::fill(
                i18n::t(i18n::MAC_ISSUES_EDITED_AT),
                "when",
                ago_long(v.at),
            ))
            .children(plus.map(|p| div().text_color(t.colors.ok).child(p)))
            .children(minus.map(|m| div().text_color(t.colors.danger).child(m)));
        let mut lines: Vec<AnyElement> = vec![];
        for (k, h) in hunks(&v.old, &v.new, CONTEXT).into_iter().enumerate() {
            let at = if h.new_lines == 0 {
                i18n::fill(
                    i18n::t(i18n::MAC_ISSUES_REMOVED_AT_LINE),
                    "n",
                    h.new_start.max(1),
                )
            } else {
                i18n::fill(i18n::t(i18n::MAC_ISSUES_LINE_N), "n", h.new_start)
            };
            lines.push(
                div()
                    .when(k > 0, |d| d.mt(px(10.)))
                    .px(px(8.))
                    .h(px(22.))
                    .flex()
                    .items_center()
                    .text_size(t.text.small)
                    .text_color(t.colors.text_quaternary)
                    .child(at)
                    .into_any_element(),
            );
            for l in h.lines {
                let (mark, bg, fg) = match l.change {
                    Change::Added => ("+", Some(t.colors.ok.opacity(0.14)), t.colors.text),
                    Change::Removed => ("−", Some(t.colors.danger.opacity(0.14)), t.colors.text),
                    Change::Kept => (" ", None, t.colors.text_tertiary),
                };
                lines.push(
                    div()
                        .px(px(8.))
                        .py(px(1.))
                        .flex()
                        .gap(px(8.))
                        .when_some(bg, |d, bg| d.bg(bg))
                        .font_family(ui::FONT_MONO)
                        .text_size(t.text.small)
                        .text_color(fg)
                        .child(div().flex_none().w(px(10.)).child(mark))
                        .child(div().flex_1().min_w_0().child(l.text))
                        .into_any_element(),
                );
            }
        }
        let footer = if deleting {
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    div()
                        .flex_1()
                        .text_size(t.text.small)
                        .text_color(t.colors.text_secondary)
                        .child(i18n::t(i18n::MAC_ISSUES_DELETE_VERSION_CONFIRM)),
                )
                .child(
                    button(
                        "desc-delete-cancel",
                        i18n::t(i18n::MAC_ISSUES_CANCEL),
                        BtnKind::Secondary,
                        false,
                        cx,
                    )
                    .on_click(cx.listener(
                        move |this, _: &ClickEvent, _, cx| {
                            this.open_description_version(issue, version, cx)
                        },
                    )),
                )
                .child(
                    button(
                        "desc-delete-ok",
                        i18n::t(i18n::MAC_ISSUES_DELETE),
                        BtnKind::Danger,
                        false,
                        cx,
                    )
                    .on_click(cx.listener(
                        move |this, _: &ClickEvent, _, cx| {
                            this.delete_description_version(version, cx)
                        },
                    )),
                )
        } else {
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .when(admin, |d| {
                    d.child(
                        button(
                            "desc-delete",
                            i18n::t(i18n::MAC_ISSUES_DELETE_VERSION),
                            BtnKind::Ghost,
                            false,
                            cx,
                        )
                        .on_click(cx.listener(
                            move |this, _: &ClickEvent, _, cx| {
                                this.proj.dlg = Some(Dlg::DescriptionVersion {
                                    issue,
                                    version,
                                    deleting: true,
                                });
                                cx.notify();
                            },
                        )),
                    )
                })
                .child(div().flex_1())
                .child(
                    button(
                        "desc-close",
                        i18n::t(i18n::MAC_ISSUES_CLOSE),
                        BtnKind::Secondary,
                        false,
                        cx,
                    )
                    .on_click(
                        cx.listener(|this, _: &ClickEvent, _, cx| this.close_project_dialog(cx)),
                    ),
                )
        };
        card.child(
            div()
                .p(px(20.))
                .pt(px(6.))
                .child(byline)
                .child(
                    div()
                        .id("desc-diff")
                        .mt(px(12.))
                        .max_h(px(420.))
                        .overflow_y_scroll()
                        .rounded(t.radii.md)
                        .border_1()
                        .border_color(t.colors.border_subtle)
                        .py(px(6.))
                        .flex()
                        .flex_col()
                        .children(lines)
                        .with_scrollbar(),
                )
                .child(div().mt(px(16.)).child(footer)),
        )
        .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_change_reads_as_counts() {
        assert_eq!(change_words(12, 3), (Some("+12".into()), Some("−3".into())));
        assert_eq!(change_words(0, 2), (None, Some("−2".into())));
        assert_eq!(change_words(0, 0), (Some("+0".into()), None));
    }
}
