import { describe, expect, it } from "vitest";
import type { Project } from "@/api/generated";
import { arranged, grouping } from "./arrange";

const project = (id: string, more: Partial<Project> = {}): Project => ({
  id,
  name: id,
  summary: "",
  status: "planned",
  color: "#000000",
  icon: "star",
  priority: 0,
  label_ids: [],
  team_ids: [],
  progress: { done: 0, total: 0 },
  ...more,
});

describe("arranging the project list", () => {
  const all = [
    project("a", { priority: 0, target_on: 20, label_ids: ["x"] }),
    project("b", { priority: 3, status: "in_progress", start_on: 5 }),
    project("c", { priority: 1, target_on: 10 }),
  ];
  const waits = [{ project_id: "b", blocker_id: "a" }];
  const ids = (list: Project[]) => list.map((p) => p.id).join("");

  it("filters by any value of each property, all of them together", () => {
    expect(ids(arranged(all, { priority: ["1", "3"] }, waits))).toBe("bc");
    expect(ids(arranged(all, { priority: ["1", "3"], status: ["in_progress"] }, waits))).toBe("b");
    expect(ids(arranged(all, { label: ["x"] }, waits))).toBe("a");
  });

  it("filters by dependency", () => {
    expect(ids(arranged(all, { dependency: ["blocked"] }, waits))).toBe("b");
    expect(ids(arranged(all, { dependency: ["blocking"] }, waits))).toBe("a");
    expect(ids(arranged(all, { dependency: ["broken"] }, waits))).toBe("b");
  });

  it("orders urgent first and the nearest date first, unset last", () => {
    expect(ids(arranged(all, { order: "priority" }, waits))).toBe("cba");
    expect(ids(arranged(all, { order: "target" }, waits))).toBe("cab");
  });

  it("heads by label, with the rest under none", () => {
    const { headings, of } = grouping("label", [{ id: "x", name: "X" }]);
    expect(headings.map((h) => h.key)).toEqual(["x", "none"]);
    expect(all.map(of)).toEqual([["x"], ["none"], ["none"]]);
  });
});
