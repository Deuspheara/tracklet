import { describe, expect, it } from "vitest";
import { ancestors, canNest, family, outline, rollUp } from "./model";

const node = (id: string, parent: string | null = null) => ({ id, parent });
const tree = [node("a"), node("b", "a"), node("c", "b"), node("d")];

describe("initiatives", () => {
  it("know who is above and under whom", () => {
    expect(family(tree, "a")).toEqual(["a", "b", "c"]);
    expect(ancestors(tree, "c")).toEqual(["b", "a"]);
  });

  it("refuse a loop and too deep a nest", () => {
    expect(canNest(tree, "a", "c")).toBe(false);
    expect(canNest(tree, "d", "c")).toBe(true);
    const deep = [...tree, node("e", "c"), node("f", "e")];
    expect(canNest(deep, "d", "f")).toBe(false);
  });

  it("list each under its parent, and a loop all the same", () => {
    expect(outline(tree).map((o) => `${o.depth}${o.node.id}`)).toEqual(["0a", "1b", "2c", "0d"]);
    const loop = [node("x", "y"), node("y", "x")];
    expect(outline(loop)).toHaveLength(2);
  });

  it("add up their projects", () => {
    expect(
      rollUp([
        { total: 2, done: 1 },
        { total: 3, done: 3 },
      ]),
    ).toEqual({ total: 5, done: 4 });
  });
});
