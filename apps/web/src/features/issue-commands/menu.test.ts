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

  it("offers a move to another team after the favorite, as the desktop does", () => {
    const commands = ["copy-link", "team", "favorite", "duplicate"].map(
      (id) => ({ id }) as IssueCommand,
    );
    expect(menuGroups(commands).map((g) => g.map((c) => c.id))).toEqual([
      ["duplicate", "favorite", "team", "copy-link"],
    ]);
  });

  it("offers following an issue beside its favorite (TRK-194)", () => {
    const commands = ["team", "unsubscribe", "favorite", "subscribe"].map(
      (id) => ({ id }) as IssueCommand,
    );
    expect(menuGroups(commands).map((g) => g.map((c) => c.id))).toEqual([
      ["favorite", "subscribe", "unsubscribe", "team"],
    ]);
  });
});
