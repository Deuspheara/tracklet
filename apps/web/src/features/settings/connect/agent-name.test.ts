import { describe, expect, test } from "vitest";
import { AGENT_NAME_MAX, freeName, nameProblem } from "./agent-name";

describe("naming an agent", () => {
  test("a name in use gets the next free number, whatever its case", () => {
    expect(freeName("Claude Code", [])).toBe("Claude Code");
    expect(freeName("Claude Code", ["claude code", "Claude Code 2", "Ada"])).toBe("Claude Code 3");
    expect(freeName("Codex", ["Codex 2"])).toBe("Codex");
  });

  test("a blank or too long name is refused before the server sees it", () => {
    expect(nameProblem("  ")).toBe("Give it a name.");
    expect(nameProblem(` ${"a".repeat(AGENT_NAME_MAX)} `)).toBeNull();
    expect(nameProblem("a".repeat(AGENT_NAME_MAX + 1))).toMatch(/At most 60/);
    expect(nameProblem("HomeControl App")).toBeNull();
  });
});
