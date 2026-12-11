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
import { language, t } from "@/i18n";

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
  handover: t("admin.delete.blocker.handover"),
  workspace_deletion: t("admin.delete.blocker.workspace"),
  unticked: t("admin.delete.blocker.unticked"),
};

/** What the account's deletion does to one workspace. */
export function outcomeText(w: WorkspaceOutcome): string {
  switch (w.outcome) {
    case "leave":
      return t("admin.delete.outcome.leave");
    case "handover_needed":
      return t("admin.delete.outcome.handover", { count: w.other_members });
    case "deleted_with_you":
      return t("admin.delete.outcome.deleted");
  }
}

/** `a, b and c`: British English, for no comma before the "and". */
const list = new Intl.ListFormat(language === "en" ? "en-GB" : language);

/** The signed-in places and keys that go, as a sentence; null when there are none. */
export function goesText(goes: Goes): string | null {
  const parts = [
    goes.sessions > 0 && t("admin.delete.sessions", { count: goes.sessions }),
    goes.api_keys > 0 && t("admin.delete.apiKeys", { count: goes.api_keys }),
    goes.connected_apps > 0 && t("admin.delete.connectedApps", { count: goes.connected_apps }),
    goes.devices > 0 && t("admin.delete.phones", { count: goes.devices }),
  ].filter((p): p is string => typeof p === "string");
  return parts.length ? list.format(parts) : null;
}

/** What a refused or failed deletion says, and the fresh preview a refusal brings. */
export interface Failure {
  message: string;
  preview?: DeletionPreview;
}

const REFUSALS: Record<Refusal, string> = {
  handover_needed: BLOCKER_TEXT.handover,
  preview_changed: t("admin.delete.refused.changed"),
  workspace_deletion_unsupported: BLOCKER_TEXT.workspace_deletion,
  in_progress: t("admin.delete.refused.inProgress"),
};

const isRefusal = (body: unknown): body is DeletionRefused =>
  typeof body === "object" && body !== null && "reason" in body && "preview" in body;

export function failureOf(error: unknown): Failure {
  if (!(error instanceof ApiError)) return { message: t("admin.delete.failed") };
  if (error.status === 409 && isRefusal(error.body)) {
    return { message: REFUSALS[error.body.reason] ?? error.message, preview: error.body.preview };
  }
  if (error.status === 400) {
    return { message: t("admin.delete.badCode") };
  }
  if (error.status === 429) return { message: t("admin.delete.tooMany") };
  return { message: error.message };
}
