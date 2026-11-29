import { describe, expect, it } from "vitest";
import { addGroup, emptyFilter, inGroup, isEmpty, parseFilter, toggleValue } from "./model";

describe("filters", () => {
  it("add a value, then another, then take both away", () => {
    const one = toggleValue(emptyFilter(), "priority", 1);
    const two = toggleValue(one, "priority", 2);
    expect(two.clauses).toEqual([{ f: "priority", o: "is", v: [1, 2] }]);
    expect(isEmpty(toggleValue(toggleValue(two, "priority", 1), "priority", 2))).toBe(true);
  });

  it("change a nested group and leave the rest", () => {
    const grouped = addGroup(toggleValue(emptyFilter(), "assignee", "me"));
    const changed = inGroup(grouped, [0], (g) => toggleValue(g, "label", "none"));
    expect(changed.clauses).toBe(grouped.clauses);
    expect(changed.groups[0]).toMatchObject({ any: true, clauses: [{ f: "label", o: "any" }] });
  });

  it("read old views and skip what is unknown", () => {
    const read = parseFilter({
      kinds: [2],
      priority: 1,
      clauses: [{ f: "from_the_future", o: "is", v: [] }],
    });
    expect(read.clauses.map((c) => c.f)).toEqual(["status", "priority"]);
    expect(parseFilter("nonsense")).toEqual(emptyFilter());
  });
});
