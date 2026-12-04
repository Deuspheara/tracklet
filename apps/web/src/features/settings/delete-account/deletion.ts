/**
 * Deleting one's account: what the server's preview means for the page, and what its refusals
 * say. The words follow the public "Deleting your account" page. Pure.
 */
import { ApiError } from "@/api/errors";
import type {
  DeletionPreview,
  DeletionRefused,
  Goes,
  Refusal,
  WorkspaceOutcome,
} from "@/api/generated";

export type Blocker =
  /** A workspace needs another owner first. */
  | "handover"
  /** A workspace would go with the account, which the server cannot do yet. */
  | "workspace_deletion"
  /** A workspace that goes with the account is not ticked yet. */
  | "unticked";

/** What stops the deletion now, first things first; null when the code may be sent. */
export function blocker(preview: DeletionPreview, ticked: ReadonlySet<string>): Blocker | null {
  if (preview.workspaces.some((w) => w.outcome === "handover_needed")) return "handover";
  const alone = soloWorkspaces(preview);
  if (alone.length > 0 && !preview.workspace_deletion_supported) return "workspace_deletion";
  if (alone.some((w) => !ticked.has(w.id))) return "unticked";
  return null;
}

/** The workspaces that go with the account: those the person is the only member of. */
export const soloWorkspaces = (preview: DeletionPreview): WorkspaceOutcome[] =>
  preview.workspaces.filter((w) => w.outcome === "deleted_with_you");

export const BLOCKER_TEXT: Record<Blocker, string> = {
  handover: "Make another member owner of the workspaces marked below first.",
  workspace_deletion:
    "You are the only member of a workspace below. It cannot be deleted with your account yet: write to the server’s operator to have both deleted.",
  unticked: "Tick each workspace that is deleted with your account.",
};

/** What the account's deletion does to one workspace. */
export function outcomeText(w: WorkspaceOutcome): string {
  switch (w.outcome) {
    case "leave":
      return "You leave it. What you wrote stays.";
    case "handover_needed":
      return `You are its only owner and ${others(w.other_members)} in it: make one of them owner first.`;
    case "deleted_with_you":
      return "You are its only member: it is deleted with your account.";
  }
}

const others = (n: number) => (n === 1 ? "1 other person is" : `${n} other people are`);

const count = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;

/** The signed-in places and keys that go, as a sentence; null when there are none. */
export function goesText(goes: Goes): string | null {
  const parts = [
    goes.sessions > 0 &&
      count(goes.sessions, "signed-in browser or app", "signed-in browsers and apps"),
    goes.api_keys > 0 && count(goes.api_keys, "API key", "API keys"),
    goes.connected_apps > 0 && count(goes.connected_apps, "connected app", "connected apps"),
    goes.devices > 0 && count(goes.devices, "registered phone", "registered phones"),
  ].filter((p): p is string => typeof p === "string");
  if (parts.length === 0) return null;
  const last = parts.pop();
  return parts.length ? `${parts.join(", ")} and ${last}` : (last ?? null);
}

/** What a refused or failed deletion says, and the fresh preview a refusal brings. */
export interface Failure {
  message: string;
  preview?: DeletionPreview;
}

const REFUSALS: Record<Refusal, string> = {
  handover_needed: BLOCKER_TEXT.handover,
  preview_changed: "What would be deleted has changed. Look at it again below.",
  workspace_deletion_unsupported: BLOCKER_TEXT.workspace_deletion,
  in_progress: "This account is already being deleted.",
};

const isRefusal = (body: unknown): body is DeletionRefused =>
  typeof body === "object" && body !== null && "reason" in body && "preview" in body;

export function failureOf(error: unknown): Failure {
  if (!(error instanceof ApiError)) return { message: "Something went wrong" };
  if (error.status === 409 && isRefusal(error.body)) {
    return { message: REFUSALS[error.body.reason] ?? error.message, preview: error.body.preview };
  }
  if (error.status === 400) {
    return {
      message: "That code is wrong or has expired. Check the latest mail, or send a new code.",
    };
  }
  if (error.status === 429) return { message: "Too many tries. Wait a while, then try again." };
  return { message: error.message };
}
