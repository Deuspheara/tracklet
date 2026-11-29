import { describe, expect, test } from "vitest";
import type { IssueGroup } from "@/api/generated";
import { directory, ids, issue } from "@/test/fixtures";
import { patched } from "./patch";
import { buildRows, type Input, moveCursor } from "./rows";

const states = new Map(directory.teams[0]?.states.map((s) => [s.id, s]));
const heading = (key: string, name: string, more: Partial<IssueGroup> = {}): IssueGroup => ({
  key,
  name,
  state_ids: [],
  count: 1,
  parts: [],
  ...more,
});
const todo = heading("status:1:Todo", "Todo", { kind: 1, count: 2 });
const two = [issue(), issue({ id: "b", identifier: "ENG-2" })];

const rows = (more: Partial<Input> = {}) =>
  buildRows({
    groups: [todo],
    issues: two,
    layout: { grouping: "Status", parts: "None", nested: false, empty: false },
    states,
    collapsed: new Set(),
    heading: (_by, key) => heading(key, key, { kind: 2 }),
    ...more,
  });
const shape = (list: ReturnType<typeof buildRows>) =>
  list.map((r) =>
    r.kind === "group"
      ? `${"#".repeat(r.depth + 1)} ${r.group.name}`
      : `${"  ".repeat(r.indent)}${r.issue.identifier}`,
  );

describe("the rows of a list", () => {
  test("a heading, then its issues", () => {
    expect(shape(rows())).toEqual(["# Todo", "ENG-1", "ENG-2"]);
  });

  test("a folded group keeps only its heading", () => {
    expect(shape(rows({ collapsed: new Set([todo.key]) }))).toEqual(["# Todo"]);
  });

  test("a moved issue shows under its new status, above, before the server says so", () => {
    const moved = [patched(two[0] as (typeof two)[0], { state_id: ids.progress }), two[1] as never];
    expect(shape(rows({ issues: moved }))).toEqual([
      "# status:2:In Progress",
      "ENG-1",
      "# Todo",
      "ENG-2",
    ]);
  });

  test("second headings sit under the first, and sub-issues under their parents", () => {
    const urgent = heading("priority:1", "Urgent");
    const family = [issue({ priority: 1 }), issue({ id: "b", parent_id: ids.issue, priority: 1 })];
    const list = rows({
      groups: [{ ...todo, parts: [urgent] }],
      issues: family,
      layout: { grouping: "Status", parts: "Priority", nested: true, empty: false },
    });
    expect(shape(list)).toEqual(["# Todo", "## Urgent", "ENG-1", "  ENG-1"]);
  });

  test("empty headings show only when asked for", () => {
    const none = heading("status:0:Backlog", "Backlog", { kind: 0, count: 0 });
    expect(shape(rows({ groups: [todo, none] }))).not.toContain("# Backlog");
    const layout = { grouping: "Status", parts: "None", nested: false, empty: true } as const;
    expect(shape(rows({ groups: [todo, none], layout }))).toContain("# Backlog");
  });

  test("an ungrouped list has no heading", () => {
    const layout = { grouping: "None", parts: "None", nested: false, empty: false } as const;
    expect(shape(rows({ layout }))).toEqual(["ENG-1", "ENG-2"]);
  });

  test("the cursor walks over issues, not headings, and stops at the ends", () => {
    const list = rows();
    expect(moveCursor(list, null, 1)).toBe(ids.issue);
    expect(moveCursor(list, ids.issue, 1)).toBe("b");
    expect(moveCursor(list, "b", 1)).toBe("b");
    expect(moveCursor(list, ids.issue, -1)).toBe(ids.issue);
    expect(moveCursor([], null, 1)).toBeNull();
  });
});

test("a patch clears with null and leaves what it does not name", () => {
  const before = issue({ assignee_id: ids.me, priority: 2 });
  expect(patched(before, { assignee_id: null })).toMatchObject({ assignee_id: null, priority: 2 });
  expect(patched(before, {})).toEqual(before);
});
