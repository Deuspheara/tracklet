//! What the connections pages do: load the list, open a connector, connect it in the browser,
//! sync now, disconnect and each team's choice of resources. The server holds all of it.
//!
//! Owns: `Tracklet::{load_connectors, open_connector, close_connector, refresh_connector,
//! connect_connector, sync_connection, disconnect_connection, choose_team_resources}`.
//! Entry points: `settings_load_remote` (page entry) and the pages' controls.
//! Depends on: `services::api_connectors`.
use super::super::*;
use crate::i18n;
use crate::services::api_connectors::ConnectorInfo;
use std::time::Duration;

const PAGE: SettingsPage = SettingsPage::Connections;
/// Syncs happen on their own: how often an open connector is looked at again.
const LOOK_AGAIN: Duration = Duration::from_secs(5);

impl Tracklet {
    fn connectors_api(&self) -> ApiClient {
        #[cfg(test)]
        if let Some(api) = &self.settings.connections.api {
            return api.clone();
        }
        self.settings_api()
    }

    /// Fetch the list, and the open connector if there is one.
    pub(crate) fn load_connectors(&mut self, cx: &mut Context<Self>) {
        if !self.settings.remote_enabled || self.settings_my_role() < ROLE_ADMIN {
            return;
        }
        let seq = self.settings.connections.list.begin();
        let fut = self.connectors_api().connectors();
        cx.spawn(async move |this, cx| {
            let res = fut.await;
            let _ = this.update(cx, |t, cx| {
                t.settings.connections.list.finish(seq, res);
                cx.notify();
            });
        })
        .detach();
        if self.settings.connections.open.is_some() {
            self.watch_connector(cx);
        }
        cx.notify();
    }

    /// Show one connector's screen.
    pub(crate) fn open_connector(&mut self, id: String, cx: &mut Context<Self>) {
        self.settings.connections.open = Some(id);
        self.settings.connections.listed.clear();
        self.watch_connector(cx);
        cx.notify();
    }

    /// Back to the list.
    pub(crate) fn close_connector(&mut self, cx: &mut Context<Self>) {
        self.settings.connections.open = None;
        self.settings.connections.visit += 1;
        self.load_connectors(cx);
    }

    /// Fetch the open connector and keep it current while its screen is shown.
    fn watch_connector(&mut self, cx: &mut Context<Self>) {
        self.settings.connections.visit += 1;
        self.refresh_connector(cx);
        let visit = self.settings.connections.visit;
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(LOOK_AGAIN).await;
                let more = this.update(cx, |t, cx| {
                    let here =
                        t.view == View::Settings(PAGE) && t.settings.connections.visit == visit;
                    let connected = t
                        .settings
                        .connections
                        .current()
                        .is_some_and(|s| !s.connections.is_empty());
                    if here && connected {
                        t.refresh_connector(cx);
                    }
                    here
                });
                if !matches!(more, Ok(true)) {
                    return;
                }
            }
        })
        .detach();
    }

    pub(crate) fn refresh_connector(&mut self, cx: &mut Context<Self>) {
        let Some(open) = self.settings.connections.open.clone() else {
            return;
        };
        if !self.settings.remote_enabled {
            return;
        }
        let seq = self.settings.connections.status.begin();
        let fut = self.connectors_api().connector_status(&open);
        cx.spawn(async move |this, cx| {
            let res = fut.await;
            let _ = this.update(cx, |t, cx| {
                t.settings
                    .connections
                    .status
                    .finish(seq, res.map(|s| vec![s]));
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// The web app's page of a connector: the provider sends the person back there, signed in.
    pub(crate) fn connector_web_address(&self, info: &ConnectorInfo) -> String {
        let base = self.settings_api().base;
        let here = self.workspace_id();
        let page = match &info.page {
            Some(page) => page.clone(),
            None => format!("connections/{}", info.id),
        };
        match self.nav.workspaces.iter().find(|w| w.id == here) {
            Some(w) => format!("{base}/app/{}/settings/{page}", w.slug),
            None => format!("{base}/app"),
        }
    }

    /// Connecting happens in the browser.
    pub(crate) fn connect_connector(&mut self, info: &ConnectorInfo, cx: &mut Context<Self>) {
        let address = self.connector_web_address(info);
        cx.open_url(&address);
        self.settings_toast(i18n::t(i18n::MAC_INTEGRATIONS_CONTINUE_IN_YOUR_BROWSER));
        cx.notify();
    }

    /// Read a connection again now.
    pub(crate) fn sync_connection(&mut self, connection: Uuid, cx: &mut Context<Self>) {
        let Some(open) = self.settings.connections.open.clone() else {
            return;
        };
        if !self.settings.connections.pending.insert(connection) {
            return;
        }
        let fut = self.connectors_api().connector_sync(&open, connection);
        cx.spawn(async move |this, cx| {
            let res = fut.await;
            let _ = this.update(cx, |t, cx| {
                t.settings.connections.pending.remove(&connection);
                match res {
                    Ok(()) => t.settings_toast(i18n::t(i18n::MAC_INTEGRATIONS_SYNC_ASKED_FOR)),
                    Err(e) => t.settings_toast(e),
                }
                t.refresh_connector(cx);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Remove a connection (confirmed in a dialog).
    pub(crate) fn disconnect_connection(
        &mut self,
        provider: String,
        connection: Uuid,
        cx: &mut Context<Self>,
    ) {
        if self.settings.busy {
            return;
        }
        self.settings.busy = true;
        self.settings.error = None;
        let fut = self
            .connectors_api()
            .connector_disconnect(&provider, connection);
        cx.spawn(async move |this, cx| {
            let res = fut.await;
            let _ = this.update(cx, |t, cx| {
                t.settings.busy = false;
                match res {
                    Ok(()) => {
                        t.close_settings_dialog(cx);
                        t.settings_toast(i18n::t(i18n::MAC_INTEGRATIONS_ACCOUNT_DISCONNECTED));
                        t.refresh_connector(cx);
                    }
                    Err(e) if t.settings.dialog.is_some() => t.settings.error = Some(e),
                    Err(e) => t.settings_toast(e),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// A team takes all of the open connector's resources (`None`) or these.
    pub(crate) fn choose_team_resources(
        &mut self,
        team: Uuid,
        resources: Option<Vec<String>>,
        cx: &mut Context<Self>,
    ) {
        let Some(open) = self.settings.connections.open.clone() else {
            return;
        };
        // Shown at once; the server's answer replaces it.
        if let Some(status) = self.settings.connections.status.items.first_mut()
            && let Some(choice) = status.choices.iter_mut().find(|c| c.id == team)
        {
            choice.resources = resources.clone();
        }
        let fut = self
            .connectors_api()
            .connector_choose(&open, team, resources);
        cx.spawn(async move |this, cx| {
            let res = fut.await;
            let _ = this.update(cx, |t, cx| {
                if let Err(e) = res {
                    t.settings_toast(e);
                }
                t.refresh_connector(cx);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
}
