import { describe, expect, it } from "vitest";
import { ApiError } from "@/api/errors";
import type { DeletionPreview, WorkspaceOutcome } from "@/api/generated";
import { blocker, failureOf, goesText, outcomeText } from "./deletion";

const space = (outcome: WorkspaceOutcome["outcome"], id: string = outcome): WorkspaceOutcome => ({
  id,
  name: id,
  slug: id,
  outcome,
  other_members: 2,
  personal_rows: 0,
});
const preview = (
  workspaces: WorkspaceOutcome[],
  workspace_deletion_supported = false,
): DeletionPreview => ({
  email: "ada@acme.test",
  workspaces,
  goes: { sessions: 1, devices: 0, api_keys: 0, connected_apps: 0 },
  deleted_name: "Deleted user",
  workspace_deletion_supported,
});

describe("what stops a deletion", () => {
  it("lets a member who only leaves go on", () => {
    expect(blocker(preview([space("leave")]), new Set())).toBeNull();
  });

  it("asks for another owner first, before anything else", () => {
    const both = preview([space("deleted_with_you"), space("handover_needed")]);
    expect(blocker(both, new Set())).toBe("handover");
  });

  it("refuses a workspace that would go with the account while the server cannot do it", () => {
    expect(blocker(preview([space("deleted_with_you")]), new Set(["deleted_with_you"]))).toBe(
      "workspace_deletion",
    );
  });

  it("waits for each workspace that goes to be ticked once the server can", () => {
    const two = preview([space("deleted_with_you", "a"), space("deleted_with_you", "b")], true);
    expect(blocker(two, new Set(["a"]))).toBe("unticked");
    expect(blocker(two, new Set(["a", "b"]))).toBeNull();
  });
});

describe("the words", () => {
  it("counts what is signed in, in one sentence", () => {
    expect(goesText({ sessions: 2, devices: 1, api_keys: 1, connected_apps: 0 })).toBe(
      "2 signed-in browsers and apps, 1 API key and 1 registered phone",
    );
    expect(goesText({ sessions: 1, devices: 0, api_keys: 0, connected_apps: 0 })).toBe(
      "1 signed-in browser or app",
    );
    expect(goesText({ sessions: 0, devices: 0, api_keys: 0, connected_apps: 0 })).toBeNull();
  });

  it("says who else is in a workspace that needs another owner", () => {
    expect(outcomeText({ ...space("handover_needed"), other_members: 1 })).toBe(
      "You are its only owner and 1 other person is in it: make one of them owner first.",
    );
  });
});

describe("a refused deletion", () => {
  it("reads a wrong code, a refusal with its fresh preview, and too many tries", () => {
    expect(failureOf(new ApiError("invalid or expired code", 400, null)).message).toMatch(
      /wrong or has expired/,
    );
    const now = preview([space("leave")]);
    const changed = failureOf(
      new ApiError("changed", 409, { error: "changed", reason: "preview_changed", preview: now }),
    );
    expect(changed.message).toMatch(/has changed/);
    expect(changed.preview).toBe(now);
    const solo = failureOf(
      new ApiError("solo", 409, {
        error: "solo",
        reason: "workspace_deletion_unsupported",
        preview: now,
      }),
    );
    expect(solo.message).toMatch(/cannot be deleted with your account yet/);
    expect(failureOf(new ApiError("slow down", 429, null)).message).toMatch(/Too many tries/);
  });
});
