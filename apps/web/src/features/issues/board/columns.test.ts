import { describe, expect, it } from "vitest";
import type { IssueGroup } from "@/api/generated";
import { directory, ids, issue } from "@/test/fixtures";
import { boardLanes, statusColumns } from "./columns";

const team = directory.teams[0]?.states ?? [];
const states = new Map(team.map((s) => [s.id, s]));
const shape = (lanes: ReturnType<typeof boardLanes>) =>
  lanes.map((lane) => lane.columns.map((c) => [c.group.name, c.issues.length]));

describe("a board", () => {
  it("has a column per status, empty ones too", () => {
    const lanes = boardLanes({
      headings: statusColumns(team),
      issues: [issue({ state_id: ids.progress })],
      grouping: "Status",
      parts: "None",
      states,
    });
    expect(shape(lanes)).toEqual([
      [
        ["Todo", 0],
        ["In Progress", 1],
      ],
    ]);
  });

  it("has a row per heading of the sub-grouping", () => {
    const urgent: IssueGroup = {
      key: "priority:1",
      name: "Urgent",
      value: "1",
      state_ids: [],
      count: 1,
      parts: [],
    };
    const lanes = boardLanes({
      headings: statusColumns(team).map((c) => ({ ...c, parts: [urgent] })),
      issues: [issue({ priority: 1 })],
      grouping: "Status",
      parts: "Priority",
      states,
    });
    expect(lanes.map((l) => l.group?.name)).toEqual(["Urgent"]);
    expect(shape(lanes)[0]?.[0]).toEqual(["Todo", 1]);
  });
});
