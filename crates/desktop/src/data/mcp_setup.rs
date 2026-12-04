//! What to type or click so a coding tool reaches this server over MCP: the address, one snippet
//! per tool and the one-click install links.
//!
//! Owns: `McpClient`, `endpoint`, `Snippet`, `snippet`, `install_link`, `KEY_PLACEHOLDER`.
//! Not allowed: UI, network, or keeping a key.
use base64::Engine as _;
use serde_json::{Value, json};

/// Stands where the key goes until one is made.
pub const KEY_PLACEHOLDER: &str = "<your key>";

/// The name the server gets in a tool's settings.
const NAME: &str = "tracklet";

/// A tool with its own way of adding a server.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum McpClient {
    #[default]
    ClaudeCode,
    Codex,
    Cursor,
    VsCode,
    Other,
}

impl McpClient {
    pub const ALL: [McpClient; 5] = [
        McpClient::ClaudeCode,
        McpClient::Codex,
        McpClient::Cursor,
        McpClient::VsCode,
        McpClient::Other,
    ];

    pub fn label(self) -> &'static str {
        match self {
            McpClient::ClaudeCode => "Claude Code",
            McpClient::Codex => "Codex",
            McpClient::Cursor => "Cursor",
            McpClient::VsCode => "VS Code",
            McpClient::Other => "Other",
        }
    }

    /// What a new key for this tool is called unless renamed. Another tool has no name to
    /// suggest: the person names the bot, so that each one shows up as itself (TRK-201).
    pub fn key_name(self) -> Option<&'static str> {
        match self {
            McpClient::Other => None,
            c => Some(c.label()),
        }
    }
}

/// The MCP address of the server at `server`.
pub fn endpoint(server: &str, read_only: bool) -> String {
    let tail = if read_only { "/readonly" } else { "" };
    format!("{}/mcp{tail}", server.trim_end_matches('/'))
}

/// One thing to paste, with where it goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snippet {
    pub intro: &'static str,
    pub text: String,
    pub note: Option<&'static str>,
}

fn headers(key: &str) -> Value {
    json!({ "Authorization": format!("Bearer {key}") })
}

/// How `client` is given the server at `url` and `key`.
pub fn snippet(client: McpClient, url: &str, key: &str) -> Snippet {
    let (intro, text, note) = match client {
        McpClient::ClaudeCode => (
            "Run this in a terminal:",
            format!(
                "claude mcp add --transport http --scope user {NAME} {url} \\\n  \
                 --header \"Authorization: Bearer {key}\""
            ),
            Some("Added before? Run claude mcp remove --scope user tracklet first."),
        ),
        McpClient::Codex => (
            "Add this to ~/.codex/config.toml:",
            format!(
                "[mcp_servers.{NAME}]\nurl = \"{url}\"\n\
                 http_headers = {{ \"Authorization\" = \"Bearer {key}\" }}"
            ),
            Some("If the file already has a [mcp_servers.tracklet] section, replace it."),
        ),
        McpClient::Cursor => (
            "Use the button, or put this in ~/.cursor/mcp.json:",
            format!(
                "{{\n  \"mcpServers\": {{\n    \"{NAME}\": {{\n      \"url\": {},\n      \
                 \"headers\": {{ \"Authorization\": {} }}\n    }}\n  }}\n}}",
                json!(url),
                json!(format!("Bearer {key}"))
            ),
            Some("Keep the other servers in that file: add only the tracklet entry."),
        ),
        McpClient::VsCode => (
            "Use the button, or run this in a terminal:",
            format!("code --add-mcp '{}'", vscode_server(url, key)),
            None,
        ),
        McpClient::Other => (
            "Any tool that speaks MCP over HTTP takes an address and one header:",
            format!("Address: {url}\nHeader:  Authorization: Bearer {key}"),
            None,
        ),
    };
    Snippet { intro, text, note }
}

fn vscode_server(url: &str, key: &str) -> Value {
    json!({ "name": NAME, "type": "http", "url": url, "headers": headers(key) })
}

/// Every byte but the unreserved ones escaped, as `encodeURIComponent` would for our JSON.
fn percent(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                char::from(b).to_string()
            }
            b => format!("%{b:02X}"),
        })
        .collect()
}

/// The link that makes the tool itself ask to add the server, where it has one.
pub fn install_link(client: McpClient, url: &str, key: &str) -> Option<String> {
    match client {
        McpClient::Cursor => {
            let config = json!({ "url": url, "headers": headers(key) }).to_string();
            let config = base64::engine::general_purpose::STANDARD.encode(config);
            Some(format!(
                "cursor://anysphere.cursor-deeplink/mcp/install?name={NAME}&config={}",
                percent(&config)
            ))
        }
        McpClient::VsCode => Some(format!(
            "vscode:mcp/install?{}",
            percent(&vscode_server(url, key).to_string())
        )),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const URL: &str = "https://tracker.test/mcp";

    fn unpercent(text: &str) -> String {
        let mut bytes = vec![];
        let mut rest = text.bytes();
        while let Some(b) = rest.next() {
            if b != b'%' {
                bytes.push(b);
                continue;
            }
            let hex = [rest.next().unwrap(), rest.next().unwrap()];
            let hex = std::str::from_utf8(&hex).unwrap();
            bytes.push(u8::from_str_radix(hex, 16).unwrap());
        }
        String::from_utf8(bytes).unwrap()
    }

    #[test]
    fn the_address_follows_the_server_and_the_access() {
        assert_eq!(endpoint("https://tracker.test/", false), URL);
        assert_eq!(
            endpoint("https://tracker.test", true),
            "https://tracker.test/mcp/readonly"
        );
    }

    #[test]
    fn every_tool_gets_the_address_and_the_key() {
        for client in McpClient::ALL {
            let s = snippet(client, URL, "agt_k");
            assert!(s.text.contains(URL), "{client:?}: {}", s.text);
            assert!(s.text.contains("Bearer agt_k"), "{client:?}: {}", s.text);
        }
    }

    #[test]
    fn the_cursor_and_vs_code_texts_are_valid_json() {
        let cursor = snippet(McpClient::Cursor, URL, "k").text;
        let v: Value = serde_json::from_str(&cursor).unwrap();
        assert_eq!(v["mcpServers"]["tracklet"]["url"], URL);
        let code = snippet(McpClient::VsCode, URL, "k").text;
        let inner = code
            .strip_prefix("code --add-mcp '")
            .and_then(|t| t.strip_suffix('\''))
            .unwrap();
        let v: Value = serde_json::from_str(inner).unwrap();
        assert_eq!(v["type"], "http");
        assert_eq!(v["headers"]["Authorization"], "Bearer k");
    }

    #[test]
    fn install_links_carry_the_whole_server() {
        let cursor = install_link(McpClient::Cursor, URL, "k").unwrap();
        let config = cursor.split("config=").nth(1).unwrap();
        let config = base64::engine::general_purpose::STANDARD
            .decode(unpercent(config))
            .unwrap();
        let v: Value = serde_json::from_slice(&config).unwrap();
        assert_eq!((v["url"].as_str(), v["name"].as_str()), (Some(URL), None));
        let code = install_link(McpClient::VsCode, URL, "k").unwrap();
        let v: Value = serde_json::from_str(&unpercent(code.split_once('?').unwrap().1)).unwrap();
        assert_eq!(
            (v["name"].as_str(), v["url"].as_str()),
            (Some("tracklet"), Some(URL))
        );
        assert_eq!(install_link(McpClient::ClaudeCode, URL, "k"), None);
    }
}
