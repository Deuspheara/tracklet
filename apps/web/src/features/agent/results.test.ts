import { describe, expect, it } from "vitest";
import { cardOf, stateKind } from "./results";

describe("cardOf", () => {
  it("shows a search as a list of issues, with how many there are in all", () => {
    const card = cardOf({ issues: [{ identifier: "ENG-1", title: "Crash" }], total: 40 });
    expect(card).toMatchObject({ kind: "issues", total: 40 });
  });

  it("shows one issue, however it is wrapped", () => {
    const issue = { identifier: "ENG-1", title: "Crash" };
    expect(cardOf(issue)?.kind).toBe("issue");
    expect(cardOf({ issue })?.kind).toBe("issue");
  });

  it("names the entries of other lists", () => {
    expect(cardOf({ teams: [{ name: "Engineering", key: "ENG" }] })).toEqual({
      kind: "names",
      names: ["Engineering"],
    });
  });

  it("makes no card of what it cannot read", () => {
    for (const result of [null, "text", { ok: true }, { teams: [] }]) {
      expect(cardOf(result)).toBeNull();
    }
  });

  it("reads a state's kind from its name when it is only named", () => {
    expect(stateKind({ identifier: "E-1", title: "t", status: "In Progress" })).toBe(2);
    expect(stateKind({ identifier: "E-1", title: "t", state: { name: "x", kind: 3 } })).toBe(3);
  });
});
