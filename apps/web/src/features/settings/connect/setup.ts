/**
 * What to type or click so a coding tool reaches this server over MCP: the address, one snippet
 * per tool and the one-click install links. The same texts as the desktop's. Pure.
 */

import { t } from "@/i18n";

/** Stands where the key goes until one is made. */
export const KEY_PLACEHOLDER = t("connect.keyPlaceholder");

/** The name the server gets in a tool's settings. */
const NAME = "tracklet";

export const TOOLS = [
  { id: "claude", label: "Claude Code" },
  { id: "codex", label: "Codex" },
  { id: "cursor", label: "Cursor" },
  { id: "vscode", label: "VS Code" },
  { id: "other", label: t("connect.tool.other") },
] as const;

export type Tool = (typeof TOOLS)[number]["id"];

/** What a new key for `tool` is called. */
export const keyName = (tool: Tool) =>
  tool === "other" ? "Coding agent" : (TOOLS.find((t) => t.id === tool)?.label ?? "Coding agent");

export function endpoint(server: string, readOnly: boolean): string {
  return `${server.replace(/\/+$/, "")}/mcp${readOnly ? "/readonly" : ""}`;
}

export interface Snippet {
  intro: string;
  text: string;
  note?: string;
}

const headers = (key: string) => ({ Authorization: `Bearer ${key}` });
const vscodeServer = (url: string, key: string) => ({
  name: NAME,
  type: "http",
  url,
  headers: headers(key),
});

export function snippet(tool: Tool, url: string, key: string): Snippet {
  switch (tool) {
    case "claude":
      return {
        intro: t("connect.claude.intro"),
        text: `claude mcp add --transport http --scope user ${NAME} ${url} \\\n  --header "Authorization: Bearer ${key}"`,
        note: t("connect.claude.note"),
      };
    case "codex":
      return {
        intro: t("connect.codex.intro"),
        text: `[mcp_servers.${NAME}]\nurl = "${url}"\nhttp_headers = { "Authorization" = "Bearer ${key}" }`,
        note: t("connect.codex.note"),
      };
    case "cursor":
      return {
        intro: t("connect.cursor.intro"),
        text: JSON.stringify({ mcpServers: { [NAME]: { url, headers: headers(key) } } }, null, 2),
        note: t("connect.cursor.note"),
      };
    case "vscode":
      return {
        intro: t("connect.vscode.intro"),
        text: `code --add-mcp '${JSON.stringify(vscodeServer(url, key))}'`,
      };
    case "other":
      return {
        intro: t("connect.other.intro"),
        text: t("connect.other.text", { url, key }),
      };
  }
}

/** The link that makes the tool itself ask to add the server, where it has one. */
export function installLink(tool: Tool, url: string, key: string): string | null {
  if (tool === "cursor") {
    const config = btoa(JSON.stringify({ url, headers: headers(key) }));
    return `cursor://anysphere.cursor-deeplink/mcp/install?name=${NAME}&config=${encodeURIComponent(config)}`;
  }
  if (tool === "vscode") {
    return `vscode:mcp/install?${encodeURIComponent(JSON.stringify(vscodeServer(url, key)))}`;
  }
  return null;
}
