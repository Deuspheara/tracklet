/** Issue identifiers in the agent's Markdown become links to the issues. Pure. */

/** What is left as written: code, and what already is a link or an address. */
const KEPT = /(```[\s\S]*?(?:```|$)|`[^`\n]*`|!?\[[^\]]*\]\([^)]*\)|https?:\/\/\S+)/g;

export const ISSUE_HREF = "#issue:";

/** `keys` are the workspace's team keys; only their identifiers are issues. */
export function linkIssues(markdown: string, keys: readonly string[]): string {
  if (!keys.length) return markdown;
  const words = new RegExp(`(?<![\\w/#-])((?:${keys.join("|")})-\\d+)(?![\\w-])`, "g");
  return markdown
    .split(KEPT)
    .map((part, i) => (i % 2 ? part : part.replace(words, `[$1](${ISSUE_HREF}$1)`)))
    .join("");
}
