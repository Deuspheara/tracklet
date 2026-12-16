import { expect, test } from "vitest";
import { staleReads } from "./invalidation";

test("only the reads that show a changed kind are refetched", () => {
  expect([...staleReads(["comment"])].sort()).toEqual([
    "getActivity",
    "getInbox",
    "getInsights",
    "getIssue",
    "getJournal",
    "listIssues",
  ]);
  // A status names itself on every screen that shows one.
  expect(staleReads(["workflow_state"]).has("listCycles")).toBe(true);
  // A queued, archived or deleted issue shows up where such issues are listed.
  expect(staleReads(["issue"]).has("listTriage")).toBe(true);
  expect(staleReads(["issue_trash"]).has("getArchive")).toBe(true);
  // A notification is also what makes someone follow an issue.
  expect(staleReads(["notification"])).toEqual(
    new Set(["getInbox", "getShell", "listIssues", "getInsights"]),
  );
  expect(staleReads(["workflow_state"]).has("getDirectory")).toBe(true);
  expect(staleReads(["saved_draft"])).toEqual(new Set(["getShell"]));
  expect(staleReads(["something_new"]).size).toBe(0);
});
