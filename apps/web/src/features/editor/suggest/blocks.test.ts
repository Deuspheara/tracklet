import { describe, expect, it } from "vitest";
import { blockCommands } from "./blocks";

describe("the slash menu", () => {
  it("narrows by every word typed", () => {
    expect(blockCommands("head 2").map((c) => c.id)).toEqual(["h2"]);
    expect(blockCommands("list").map((c) => c.id)).toEqual(["bullet", "numbered", "todo"]);
    expect(blockCommands("nothing like it")).toEqual([]);
  });
});
