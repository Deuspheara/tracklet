/**
 * The links in the server's mails open the app as `#/auth/<secret>`, `#/invite/<code>` or
 * `#/issue/<identifier>` (`signin_page.rs`). The secret is moved out of the address before
 * anything else runs, so it is not kept in the history.
 */

export type EmailLink =
  | { kind: "auth"; token: string }
  | { kind: "invite"; token: string }
  | { kind: "issue"; identifier: string };

export function parseEmailLink(hash: string): EmailLink | null {
  const found = /^#\/(auth|invite|issue)\/([A-Za-z0-9_-]{1,220})$/.exec(hash);
  const [, kind, value] = found ?? [];
  if (!value) return null;
  if (kind === "auth" && value.startsWith("ml_")) return { kind, token: value };
  if (kind === "invite" && value.startsWith("inv_")) return { kind, token: value };
  if (kind === "issue" && /^[A-Z0-9]{2,10}-\d{1,9}$/.test(value)) {
    return { kind, identifier: value };
  }
  return null;
}

const SIGN_IN = "tracklet.signin-link";
const INVITE = "tracklet.invitation";
/** An invitation waits this long: signing in may go through another tab. */
const INVITE_KEPT_MS = 60 * 60 * 1000;

export const keptSignInToken = () => sessionStorage.getItem(SIGN_IN);
export const dropSignInToken = () => sessionStorage.removeItem(SIGN_IN);

export function keptInvitation(now = Date.now()): string | null {
  try {
    const kept = JSON.parse(localStorage.getItem(INVITE) ?? "null") as {
      token: string;
      at: number;
    } | null;
    return kept && now - kept.at < INVITE_KEPT_MS ? kept.token : null;
  } catch {
    return null;
  }
}
export const dropInvitation = () => localStorage.removeItem(INVITE);

/** Keep what a link carries and answer the route that handles it. */
export function takeEmailLink(link: EmailLink, now = Date.now()): string {
  if (link.kind === "auth") {
    sessionStorage.setItem(SIGN_IN, link.token);
    return "link";
  }
  if (link.kind === "invite") {
    localStorage.setItem(INVITE, JSON.stringify({ token: link.token, at: now }));
    return "invite";
  }
  return `open/${link.identifier}`;
}
