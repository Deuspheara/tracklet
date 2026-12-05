/**
 * Which links of a text get a preview card, and which only a provider icon. Pure: no fetch.
 *
 * The server decides what a link previews as (`/link-preview`); this only spares it the links it
 * would refuse anyway. Mirrors `crates/server/src/previews/providers.rs` by host.
 */
import type { Line } from "@/api/generated";

/** Hosts of the allow-listed providers (Figma, Loom, YouTube, Vimeo, Miro). */
const PREVIEW_HOSTS = new Set([
  "figma.com",
  "www.figma.com",
  "loom.com",
  "www.loom.com",
  "youtube.com",
  "www.youtube.com",
  "m.youtube.com",
  "youtu.be",
  "vimeo.com",
  "www.vimeo.com",
  "miro.com",
]);

/** Links that are never asked about, only marked with their provider's icon. */
export type IconProvider = "google-docs" | "notion" | "dropbox";

/** At most this many cards under one text. */
export const MAX_CARDS = 4;

function parse(link: string): URL | null {
  if (link.length > 2000) return null;
  try {
    const url = new URL(link.trim());
    if (url.protocol !== "https:" && url.protocol !== "http:") return null;
    if (url.username || url.password || url.port) return null;
    return url;
  } catch {
    return null;
  }
}

/** Whether the server may have a preview of `link`. */
export function mayPreview(link: string): boolean {
  const url = parse(link);
  return url !== null && PREVIEW_HOSTS.has(url.hostname.toLowerCase());
}

/** The provider whose icon marks `link`, for the providers that are never asked. */
export function iconProvider(link: string): IconProvider | null {
  const url = parse(link);
  if (!url) return null;
  const host = url.hostname.toLowerCase();
  if (host === "docs.google.com" || host === "drive.google.com") return "google-docs";
  if (host === "notion.so" || host === "www.notion.so" || host.endsWith(".notion.site"))
    return "notion";
  if (host === "dropbox.com" || host === "www.dropbox.com") return "dropbox";
  return null;
}

const BARE = /https?:\/\/[^\s<>"']+/g;

/** The links of a text that may have a card, in order, once each, without their fragment. */
export function previewLinks(lines: readonly Line[]): string[] {
  const found: string[] = [];
  const add = (link: string) => {
    const clean = link.replace(/#.*$/, "").replace(/[).,;:!?]+$/, "");
    if (mayPreview(clean) && !found.includes(clean)) found.push(clean);
  };
  for (const line of lines) {
    if (line.kind === "code") continue;
    for (const span of line.spans ?? []) {
      if (span.code) continue;
      if (span.link) add(span.link);
      else for (const m of span.text.matchAll(BARE)) add(m[0]);
    }
  }
  return found.slice(0, MAX_CARDS);
}
