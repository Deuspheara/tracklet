/**
 * What the browser keeps for a person, forgotten when their session ends: here, and in the other
 * tabs of this browser.
 */
import { forgetUndo } from "@/features/undo/store";

/** How this device looks, whoever signs in. Every other `tracklet.` key goes. */
const DEVICE = new Set(["tracklet.theme", "tracklet.sidebar"]);
const INVITATION = "tracklet.invitation";
const CHANNEL = "tracklet.session";

/**
 * Forget the person's undo history and stored lists and choices. A new key is forgotten unless it
 * is named above. `keepInvitation` is for the paths that end at accepting one.
 */
export function forgetPerson({ keepInvitation = false }: { keepInvitation?: boolean } = {}) {
  forgetUndo();
  try {
    for (const key of Object.keys(localStorage)) {
      if (!key.startsWith("tracklet.") || DEVICE.has(key)) continue;
      if (keepInvitation && key === INVITATION) continue;
      localStorage.removeItem(key);
    }
  } catch {
    // Storage that cannot be used holds nothing.
  }
}

/** Tell the other tabs that the person signed out here. */
export function announceSignOut() {
  if (typeof BroadcastChannel === "undefined") return;
  const channel = new BroadcastChannel(CHANNEL);
  channel.postMessage("signed-out");
  channel.close();
}

/** Call `listener` when another tab signs out. Returns how to stop listening. */
export function onSignOutElsewhere(listener: () => void): () => void {
  if (typeof BroadcastChannel === "undefined") return () => {};
  const channel = new BroadcastChannel(CHANNEL);
  channel.onmessage = () => listener();
  return () => channel.close();
}
