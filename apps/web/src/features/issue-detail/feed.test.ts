import { describe, expect, test } from "vitest";
import type { Activity, DescriptionVersion, IssueComment, IssueDetail } from "@/api/generated";
import { buildFeed, describeChange, describeEdit, mergeEvents } from "./feed";

const comment = (id: string, at: number, parent?: string): IssueComment => ({
  id,
  created_at: at,
  author_id: "u",
  lines: [],
  reactions: [],
  parent_id: parent,
});
const change = (field: string, from: string | null, to: string | null): Activity => ({
  id: field,
  field,
  from,
  to,
  actor_id: "u",
  actor_name: "Ada",
  created_at: 25,
});

test("replies stay with their thread, everything else goes by time", () => {
  const detail = {
    issue: { created_at: 10, creator_id: "u" },
    activity: [change("title", "a", "b")],
    comments: [comment("late", 30), comment("early", 20), comment("reply", 40, "early")],
    description_versions: [],
  } as unknown as IssueDetail;
  const feed = buildFeed(detail);
  expect(feed.map((i) => i.kind)).toEqual(["created", "thread", "event", "thread"]);
  expect(feed[1]).toMatchObject({ comment: { id: "early" }, replies: [{ id: "reply" }] });
});

describe("changes read as sentences", () => {
  test.each([
    [change("state_id", "Todo", "Done"), "moved from Todo to Done"],
    [change("assignee_id", null, "Ada"), "self-assigned the issue"],
    [change("assignee_id", "Ada", null), "removed the assignee"],
    [change("assignee_id", null, "Alan"), "assigned the issue to Alan"],
    [change("due_date", null, "20000"), "set due date to 2024-10-04"],
    [change("priority", "Low", "Urgent"), "changed priority from Low to Urgent"],
    [change("priority", "No priority", "High"), "changed priority from No priority to High"],
    [change("project_id", "Atlas", null), "removed from project"],
    [
      change("github", "linked", "pull request acme/app#1 (through an agent)"),
      "linked pull request acme/app#1 (through an agent)",
    ],
    [change("github", "merged", "pull request a/b#1"), "saw pull request a/b#1 merged"],
    [
      change("github", "merged", "commit abc1234 in a/b"),
      "saw commit abc1234 in a/b reach the default branch",
    ],
    [
      change("github", "ready", "pull request a/b#1"),
      "saw pull request a/b#1 marked ready for review",
    ],
    [change("external", "linked", "merge request acme/web!4"), "linked merge request acme/web!4"],
    [
      change("external", "merged", "merge request acme/web!4"),
      "saw merge request acme/web!4 merged",
    ],
  ])("%o", (activity, sentence) => {
    expect(describeChange(activity)).toBe(sentence);
  });
});

const version = (number: number, at: number, removed = 1): DescriptionVersion => ({
  id: `v${number}`,
  number,
  author_id: "u",
  author_name: "Ada",
  created_at: at - 5,
  updated_at: at,
  added: 2,
  removed,
});

test("each version of the description is an entry at its last edit (TRK-209)", () => {
  const detail = {
    issue: { created_at: 10, creator_id: "u" },
    activity: [],
    comments: [comment("c", 30)],
    // Newest first, as the server sends them.
    description_versions: [version(2, 40), version(1, 20, 0)],
  } as unknown as IssueDetail;
  const feed = buildFeed(detail);
  expect(feed.map((i) => i.kind)).toEqual(["created", "description", "thread", "description"]);
  expect(feed[1]).toMatchObject({ version: { number: 1 } });
  expect(describeEdit(version(1, 20, 0))).toBe("wrote the description");
  expect(describeEdit(version(2, 40))).toBe("edited the description");
});

test("changes made together read as one line", () => {
  const event = (id: string, at: number, actor = "u") => ({
    kind: "event" as const,
    at,
    event: { ...change("title", "a", "b"), id, actor_id: actor, created_at: at },
  });
  const lines = mergeEvents([
    event("1", 0),
    event("2", 4000),
    event("3", 4100, "v"),
    event("4", 10_000, "v"),
  ]);
  expect(lines.map((l) => (l.kind === "events" ? l.events.length : 0))).toEqual([2, 1, 1]);
});

test("a label change says which label came and went", () => {
  expect(describeChange(change("label_ids", "Bug, Old", "Bug, New"))).toBe(
    "added label New and removed label Old",
  );
});

test("changes signed differently keep their own lines", () => {
  const signed = (id: string, how: "approved" | "automatic") => ({
    ...change(id, "a", "b"),
    signature: { prepared_by: "assistant" as const, for_name: "Ada", validated_by: "Ada", how },
  });
  const feed = [signed("title", "approved"), signed("priority", "automatic")].map((event) => ({
    kind: "event" as const,
    at: event.created_at,
    event,
  }));
  expect(mergeEvents(feed)).toHaveLength(2);
});
