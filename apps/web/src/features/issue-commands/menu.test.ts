import { describe, expect, it } from "vitest";
import type { IssueCommand } from "./commands";
import { contextGroups, menuGroups } from "./menu";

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

  it("keeps every command of the flat menu reachable in the shorter right-click one", () => {
    const ids = [
      ..."status assignee assign-me delegate priority labels due repeat reminder".split(" "),
      ..."estimate project milestone cycle parent remove-parent sub-issue relation".split(" "),
      ..."duplicate favorite subscribe unsubscribe team copy-link open".split(" "),
      ..."archive export delete".split(" "),
    ];
    const commands = ids.map((id) => ({ id }) as IssueCommand);
    const reached = contextGroups(commands)
      .flat()
      .flatMap((e) => ("folder" in e ? e.commands : [e]))
      .map((c) => c.id);
    expect(menuGroups(commands).flat()).toHaveLength(ids.length);
    expect(reached.sort()).toEqual([...ids].sort());
  });
});
