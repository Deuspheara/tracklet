//! Connection model (`ConnState`), the sidebar-footer pill and the offline banner.
//!
//! Owns: `ConnState`, `render_conn_pill`, `render_offline_banner`.
//! Entry points: `ConnState::from_status`, `Tracklet::render_conn_pill`, `Tracklet::render_offline_banner`.
//! Depends on: `sync_client::runtime::Status`.
use super::*;
use crate::i18n;

/// What the sidebar footer and the offline banner show. Derived from the sync status only.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum ConnState {
    /// No connection (or none reported yet); data comes from this device.
    Offline {
        pending: usize,
    },
    /// Handshaking after a drop.
    Reconnecting {
        pending: usize,
    },
    /// Connected and flushing local changes / catching up.
    Syncing {
        pending: usize,
    },
    Synced,
}

impl ConnState {
    pub(crate) fn from_status(s: &sync_client::runtime::Status) -> ConnState {
        use sync_client::Conn;
        let pending = s.pending + s.inflight;
        match s.conn {
            Some(Conn::Live) if pending == 0 => ConnState::Synced,
            Some(Conn::Live) | Some(Conn::CatchingUp) => ConnState::Syncing { pending },
            Some(Conn::Handshaking) => ConnState::Reconnecting { pending },
            Some(Conn::Disconnected) if s.reconnects > 0 => ConnState::Reconnecting { pending },
            _ => ConnState::Offline { pending },
        }
    }

    pub(crate) fn label(self) -> String {
        match self {
            ConnState::Synced => i18n::t(i18n::MAC_EMPTY_SYNCED).into(),
            ConnState::Syncing { pending: 0 } => i18n::t(i18n::MAC_EMPTY_SYNCING).into(),
            ConnState::Syncing { pending } => {
                i18n::fill(i18n::t(i18n::MAC_EMPTY_SYNCING_N), "n", pending)
            }
            ConnState::Reconnecting { .. } => i18n::t(i18n::MAC_EMPTY_RECONNECTING).into(),
            ConnState::Offline { pending: 0 } => i18n::t(i18n::MAC_EMPTY_OFFLINE).into(),
            ConnState::Offline { pending } => {
                i18n::fill(i18n::t(i18n::MAC_EMPTY_OFFLINE_N), "n", pending)
            }
        }
    }

    /// Tooltip / banner sentence.
    pub(crate) fn detail(self) -> String {
        let n = |p: usize| match p {
            0 => String::new(),
            1 => format!(" {}", i18n::t(i18n::MAC_EMPTY_ONE_WAITING)),
            p => format!(
                " {}",
                i18n::fill(i18n::t(i18n::MAC_EMPTY_N_WAITING), "n", p)
            ),
        };
        match self {
            ConnState::Synced => i18n::t(i18n::MAC_EMPTY_ALL_SAVED).into(),
            ConnState::Syncing { pending } => {
                i18n::fill(i18n::t(i18n::MAC_EMPTY_SENDING), "n", pending)
            }
            ConnState::Reconnecting { pending } => {
                format!("{}{}", i18n::t(i18n::MAC_EMPTY_TRYING), n(pending))
            }
            ConnState::Offline { pending } => {
                format!(
                    "{} {}{}",
                    i18n::t(i18n::MAC_EMPTY_OFFLINE_PREFIX),
                    i18n::t(i18n::MAC_EMPTY_SHOWING_DATA),
                    n(pending)
                )
            }
        }
    }

    /// The banner is only for an explicit drop, never for the unknown start-up state.
    pub(crate) fn banner(self, s: &sync_client::runtime::Status) -> bool {
        matches!(
            self,
            ConnState::Offline { .. } | ConnState::Reconnecting { .. }
        ) && matches!(
            s.conn,
            Some(sync_client::Conn::Disconnected) | Some(sync_client::Conn::Handshaking)
        )
    }
}

impl Tracklet {
    /// True when connected with nothing pending.
    pub(crate) fn conn_is_synced(&self) -> bool {
        ConnState::from_status(&self.status) == ConnState::Synced
    }

    /// Sidebar-footer pill: dot (or spinner glyph while syncing) + short label; hover explains.
    pub(crate) fn render_conn_pill(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let st = ConnState::from_status(&self.status);
        let dot = match st {
            ConnState::Synced => t.colors.ok,
            ConnState::Syncing { .. } | ConnState::Reconnecting { .. } => t.colors.warn,
            ConnState::Offline { pending: 0 } => t.colors.text_quaternary,
            ConnState::Offline { .. } => t.colors.danger,
        };
        let detail = st.detail();
        div()
            .id("conn-pill")
            .h(px(24.))
            .px(px(8.))
            .flex()
            .items_center()
            .gap(px(6.))
            .rounded_full()
            .border_1()
            .border_color(t.colors.border_strong)
            .tooltip_with_shortcut(detail, None)
            .child(div().size(px(6.)).rounded_full().bg(dot))
            .child(st.label())
            .into_any_element()
    }

    /// Non-blocking offline banner, floating at the bottom of the content area.
    pub(crate) fn render_offline_banner(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let st = ConnState::from_status(&self.status);
        if !st.banner(&self.status) {
            return None;
        }
        let t = theme(cx);
        let (ic, title) = match st {
            ConnState::Reconnecting { .. } => ("refresh-cw", i18n::t(i18n::MAC_EMPTY_RECONNECTING)),
            _ => ("wifi-off", i18n::t(i18n::MAC_EMPTY_YOU_ARE_OFFLINE)),
        };
        Some(
            div()
                .id("offline-banner")
                .absolute()
                .bottom(px(metrics::INSET + 12.))
                .left(px(self.nav.sidebar_width_now()))
                .right(px(0.))
                .px(px(16.))
                .flex()
                .justify_center()
                .child(
                    div()
                        .h(px(36.))
                        .min_w_0()
                        .pl(px(12.))
                        .pr(px(6.))
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .rounded(t.radii.lg)
                        .bg(t.colors.popover)
                        .border_1()
                        .border_color(t.colors.border_strong)
                        .shadow_lg()
                        .text_size(t.text.body)
                        .child(div().flex_none().child(icon(ic, 14., t.colors.warn)))
                        .child(
                            div()
                                .flex_none()
                                .whitespace_nowrap()
                                .font_weight(FontWeight(500.))
                                .text_color(t.colors.text)
                                .child(title),
                        )
                        .child(
                            div()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .text_color(t.colors.text_tertiary)
                                // The title beside it already says "offline".
                                .child(st.detail().replacen(
                                    &format!("{} ", i18n::t(i18n::MAC_EMPTY_OFFLINE_PREFIX)),
                                    "",
                                    1,
                                )),
                        )
                        .child(
                            secondary("offline-retry", i18n::t(i18n::MAC_EMPTY_RETRY), cx)
                                .h(px(24.))
                                .flex_none()
                                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                    this.toasts.push((
                                        i18n::t(i18n::MAC_EMPTY_RETRYING_CONNECTION).into(),
                                        web_time::Instant::now(),
                                    ));
                                    cx.notify();
                                })),
                        ),
                )
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sync_client::Conn;
    use sync_client::runtime::Status;

    fn st(conn: Option<Conn>, pending: usize, reconnects: u64) -> ConnState {
        ConnState::from_status(&Status {
            conn,
            pending,
            reconnects,
            ..Default::default()
        })
    }

    #[test]
    fn connection_states() {
        assert_eq!(st(Some(Conn::Live), 0, 0), ConnState::Synced);
        assert_eq!(
            st(Some(Conn::Live), 3, 0),
            ConnState::Syncing { pending: 3 }
        );
        assert_eq!(st(Some(Conn::Live), 3, 0).label(), "Syncing 3");
        assert_eq!(
            st(Some(Conn::Handshaking), 0, 1),
            ConnState::Reconnecting { pending: 0 }
        );
        assert_eq!(
            st(Some(Conn::Disconnected), 2, 4),
            ConnState::Reconnecting { pending: 2 }
        );
        assert_eq!(
            st(Some(Conn::Disconnected), 2, 0),
            ConnState::Offline { pending: 2 }
        );
        assert_eq!(st(None, 0, 0).label(), "Offline");
    }

    #[test]
    fn banner_only_on_explicit_drop() {
        let s = Status::default();
        assert!(!ConnState::from_status(&s).banner(&s));
        let s = Status {
            conn: Some(Conn::Disconnected),
            ..Default::default()
        };
        assert!(ConnState::from_status(&s).banner(&s));
    }
}
