/**
 * How a text points at an attached file: `attachment:<id>`, with `#<width>` for an image shown
 * narrower than the text (percent). The server and the desktop read the same links. Pure.
 */
const SCHEME = "attachment:";

export const IMAGE_WIDTHS = [25, 50, 75, 100];

export function fileLink(id: string, width = 100): string {
  return width < 100 ? `${SCHEME}${id}#${width}` : `${SCHEME}${id}`;
}

export function parseFileLink(link: string | null | undefined) {
  if (!link?.startsWith(SCHEME)) return null;
  const [id = "", width] = link.slice(SCHEME.length).split("#");
  // A looser shape would send the server a listing it refuses, with every other one asked beside it.
  if (!/^[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}$/i.test(id)) return null;
  const percent = Number(width) || 100;
  return { id, width: Math.min(100, Math.max(10, percent)) };
}

/** Where the browser fetches the file: a redirect to a short-lived signed address. */
export const fileHref = (ws: string, id: string) => `/api/web/workspaces/${ws}/attachments/${id}`;
