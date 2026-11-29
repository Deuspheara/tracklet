/** The card of a line that is one web address and nothing else, made from the address alone. Pure. */
const SITES: Record<string, string> = {
  "github.com": "GitHub",
  "figma.com": "Figma",
  "youtube.com": "YouTube",
  "youtu.be": "YouTube",
  "loom.com": "Loom",
  "docs.google.com": "Google Docs",
};

/** What the site of such a line is called, or `null` when the line is something else. */
export function linkSite(line: string): string | null {
  const text = line.trim();
  if (!/^https?:\/\/\S+$/.test(text)) return null;
  const host = text
    .replace(/^https?:\/\//, "")
    .split(/[/?#]/)[0]
    ?.replace(/^www\./, "");
  if (!host?.includes(".")) return null;
  return SITES[host] ?? host;
}
