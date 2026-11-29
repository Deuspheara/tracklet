import { describe, expect, it } from "vitest";
import { violated, wouldLoop } from "./dependencies";

const on = (project_id: string, blocker_id: string) => ({ project_id, blocker_id });

describe("project dependencies", () => {
  it("find a loop through other projects", () => {
    const all = [on("b", "a"), on("c", "b")];
    expect(wouldLoop(all, "c", "a")).toBe(true);
    expect(wouldLoop(all, "a", "c")).toBe(false);
    expect(wouldLoop(all, "a", "a")).toBe(true);
  });

  it("are broken by an early start, unless the blocker is over", () => {
    const blocker = { status: "in_progress", target_on: 10 } as const;
    expect(violated(blocker, { start_on: 9 })).toBe(true);
    expect(violated(blocker, { start_on: 10 })).toBe(false);
    expect(violated({ ...blocker, status: "completed" }, { start_on: 1 })).toBe(false);
  });
});
