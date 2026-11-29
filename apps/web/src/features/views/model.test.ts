import { describe, expect, it } from "vitest";
import { defaultDisplay } from "@/features/issues/display/model";
import { emptyFilter, toggleValue } from "@/features/issues/filter/model";
import { readView, scopeFields, scopeOf, viewJson } from "./model";

describe("saved views", () => {
  it("come back as they were saved", () => {
    const filter = toggleValue(emptyFilter(), "assignee", "me");
    const display = { ...defaultDisplay(), grouping: "Priority" as const, board: true };
    expect(readView(viewJson(filter, display))).toEqual({ filter, display });
  });

  it("read what older or broken ones hold", () => {
    expect(readView('{"priority":1}').filter.clauses[0]?.f).toBe("priority");
    expect(readView("{").display).toEqual(defaultDisplay());
  });

  it("are seen by their scope", () => {
    expect(scopeOf(scopeFields("team", "t"))).toBe("team");
    expect(scopeOf(scopeFields("workspace", "t"))).toBe("workspace");
    expect(scopeOf(scopeFields("personal", "t"))).toBe("personal");
  });
});
