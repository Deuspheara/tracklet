import { describe, expect, it } from "vitest";
import type { IssueCommand } from "./commands";
import { menuGroups } from "./menu";

describe("the right-click menu", () => {
  it("orders what there is into the desktop's groups", () => {
    const commands = ["delete", "assignee", "status", "copy-id", "mark-blocks"].map(
      (id) => ({ id }) as IssueCommand,
    );
    expect(menuGroups(commands).map((g) => g.map((c) => c.id))).toEqual([
      ["status", "assignee"],
      ["delete"],
    ]);
  });
});
