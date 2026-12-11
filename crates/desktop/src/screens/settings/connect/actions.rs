//! What the "Connect agents" page does: choose, make a key, copy the setup, open the tool.
//!
//! Owns: `choose_connect_client`, `choose_connect_access`, `fill_connect_name`,
//! `create_connect_key`, `copy_connect_setup`, `open_connect_link`, `connect_url`,
//! `connect_as_agent`, `name_problem`.
//! Depends on: `state`, `data::mcp_setup`, `services::api_client`.
use super::super::*;
use super::ConnectKey;
use crate::data::{KEY_PLACEHOLDER, McpClient, endpoint, install_link, snippet};
use crate::i18n;

/// `base`, or `base 2`, `base 3`…: the first name none of `taken` has.
fn free_name(base: &str, taken: &[&str]) -> String {
    let used = |n: &str| taken.iter().any(|t| t.eq_ignore_ascii_case(n));
    if !used(base) {
        return base.into();
    }
    (2..)
        .map(|i| format!("{base} {i}"))
        .find(|n| !used(n))
        .unwrap_or_else(|| base.into())
}

/// The longest name the server takes for an agent or a key, in characters.
pub(crate) const NAME_MAX: usize = 60;

/// Why `name` (already trimmed) cannot be an agent's name, if it cannot.
pub(crate) fn name_problem(name: &str) -> Option<&'static str> {
    if name.is_empty() {
        Some(i18n::t(i18n::MAC_INTEGRATIONS_GIVE_IT_ANAME))
    } else if name.chars().count() > NAME_MAX {
        Some(i18n::t(i18n::MAC_INTEGRATIONS_A_NAME_IS_AT_MOST60))
    } else {
        None
    }
}

impl Tracklet {
    /// The client the page calls the server with.
    fn connect_api(&self) -> ApiClient {
        self.settings_api()
    }

    /// The name typed for the next key, trimmed.
    pub(crate) fn connect_name(&self, cx: &App) -> String {
        let input = self.settings.connect_name.input.read(cx);
        input.text().trim().to_string()
    }

    /// Suggest a name for the next key: the tool's, numbered past those taken, or none for
    /// another tool. A name the person typed stays unless `fresh`.
    pub(crate) fn fill_connect_name(&mut self, fresh: bool, cx: &mut Context<Self>) {
        let typed = self.connect_name(cx);
        let c = &self.settings.connect;
        if !fresh && !typed.is_empty() && typed != c.suggested {
            return;
        }
        let mut taken: Vec<&str> = self
            .lookup
            .users
            .values()
            .map(|u| u.name.as_str())
            .collect();
        taken.extend(self.settings.tokens.items.iter().map(|t| t.name.as_str()));
        // The one made a moment ago may not have arrived by sync yet.
        taken.extend(c.key.iter().map(|k| k.name.as_str()));
        let name = c
            .client
            .key_name()
            .map(|base| free_name(base, &taken))
            .unwrap_or_default();
        self.settings
            .connect_name
            .input
            .update(cx, |i, cx| i.set_text(&name, cx));
        self.settings.connect.suggested = name;
    }

    /// The MCP address for the access chosen.
    pub(crate) fn connect_url(&self) -> String {
        endpoint(&self.connect_api().base, self.settings.connect.read_only)
    }

    /// The next key is for an agent of its own.
    pub(crate) fn connect_as_agent(&self) -> bool {
        self.settings_my_role() >= ROLE_ADMIN && !self.settings.connect.as_me
    }

    pub(crate) fn choose_connect_client(&mut self, client: McpClient, cx: &mut Context<Self>) {
        self.settings.connect.client = client;
        self.fill_connect_name(false, cx);
        cx.notify();
    }

    /// Who the key acts as and what it may do. A key made for other choices is dropped.
    pub(crate) fn choose_connect_access(
        &mut self,
        as_me: bool,
        read_only: bool,
        cx: &mut Context<Self>,
    ) {
        let c = &mut self.settings.connect;
        if (c.as_me, c.read_only) != (as_me, read_only) {
            c.as_me = as_me;
            c.read_only = read_only;
            c.forget_key();
            cx.notify();
        }
    }

    /// Ask the server for a key: a new agent in every team in sight, or a personal token.
    pub(crate) fn create_connect_key(&mut self, cx: &mut Context<Self>) {
        if self.settings.connect.busy {
            return;
        }
        let agent = self.connect_as_agent();
        let name = self.connect_name(cx);
        if let Some(problem) = name_problem(&name) {
            self.settings.connect.error = Some(problem.into());
            cx.notify();
            return;
        }
        let scopes = if self.settings.connect.read_only {
            "read"
        } else {
            "read write comment"
        };
        let api = self.connect_api();
        let fut = if agent {
            futures::future::Either::Left(api.create_agent(
                name.clone(),
                scopes.into(),
                self.settings_team_ids(),
            ))
        } else {
            futures::future::Either::Right(api.create_token(name.clone(), scopes.into()))
        };
        let c = &mut self.settings.connect;
        c.busy = true;
        c.error = None;
        let round = c.round;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = fut.await;
            let _ = this.update(cx, |t, cx| {
                let c = &mut t.settings.connect;
                if c.round != round {
                    return;
                }
                c.busy = false;
                match res {
                    Ok(new) if !new.token.is_empty() => {
                        c.key = Some(ConnectKey {
                            name: new.name.unwrap_or(name),
                            secret: new.token,
                            agent,
                        });
                        // Another key gets a name of its own.
                        t.fill_connect_name(true, cx);
                    }
                    Ok(_) => {
                        c.error =
                            Some(i18n::t(i18n::MAC_INTEGRATIONS_THE_SERVER_SENT_NO_KEY).into())
                    }
                    Err(e) => c.error = Some(e),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Put the setup of the tool shown on the clipboard, with the key if there is one.
    pub(crate) fn copy_connect_setup(&mut self, cx: &mut Context<Self>) {
        let c = &self.settings.connect;
        let key = c.key.as_ref().map(|k| k.secret.as_str());
        let text = snippet(
            c.client,
            &self.connect_url(),
            key.unwrap_or(KEY_PLACEHOLDER),
        )
        .text;
        let said = if key.is_some() {
            i18n::t(i18n::MAC_INTEGRATIONS_SETUP_COPIED)
        } else {
            i18n::t(i18n::MAC_INTEGRATIONS_COPIED_PUT_YOUR_KEY_WHERE_IT)
        };
        cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
        self.settings_toast(said);
        cx.notify();
    }

    /// Hand the server to the tool through its install link.
    pub(crate) fn open_connect_link(&mut self, cx: &mut Context<Self>) {
        let c = &self.settings.connect;
        let Some(key) = &c.key else {
            return;
        };
        if let Some(link) = install_link(c.client, &self.connect_url(), &key.secret) {
            cx.open_url(&link);
        }
    }

    /// `--route settings-connect --state <tool>|connect-key|connect-me|connect-error`.
    pub(crate) fn connect_capture(&mut self, state: Option<&str>, cx: &mut Context<Self>) {
        let c = &mut self.settings.connect;
        let key = || ConnectKey {
            name: "Claude Code".into(),
            secret: "agt_example0000000000000000000000000".into(),
            agent: true,
        };
        c.client = match state {
            Some("codex") => McpClient::Codex,
            Some("cursor") => McpClient::Cursor,
            Some("vscode") => McpClient::VsCode,
            Some("other") => McpClient::Other,
            _ => McpClient::ClaudeCode,
        };
        match state {
            Some("connect-key" | "cursor" | "vscode") => c.key = Some(key()),
            Some("connect-me") => c.as_me = true,
            Some("connect-error") => {
                c.error = Some(i18n::t(i18n::MAC_INTEGRATIONS_CANNOT_REACH_THE_SERVER).into())
            }
            _ => {}
        }
        self.fill_connect_name(true, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::{free_name, name_problem};

    #[test]
    fn a_second_key_of_a_tool_gets_a_number() {
        assert_eq!(free_name("Codex", &["Ada"]), "Codex");
        assert_eq!(free_name("Codex", &["codex", "Codex 2"]), "Codex 3");
    }

    #[test]
    fn a_name_is_one_to_sixty_characters() {
        assert!(name_problem("").is_some());
        assert_eq!(name_problem("HomeControl App"), None);
        assert_eq!(name_problem(&"é".repeat(60)), None);
        assert!(name_problem(&"a".repeat(61)).is_some());
    }
}
