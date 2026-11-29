import { expect, test } from "vitest";
import { extend, stretch, toggle } from "./selection";

const order = ["a", "b", "c", "d"];

test("ticking and ticking a range", () => {
  expect([...toggle(new Set(["a"]), "b")]).toEqual(["a", "b"]);
  expect([...toggle(new Set(["a", "b"]), "a")]).toEqual(["b"]);
  expect([...extend(new Set(), order, "c", "a")].sort()).toEqual(["a", "b", "c"]);
  expect([...extend(new Set(["a"]), order, null, "d")]).toEqual(["a", "d"]);
  expect([...extend(new Set(["a"]), order, "a", "unknown")]).toEqual(["a"]);
});

test("ticks stretch with the cursor and are taken back on the way back", () => {
  const down = stretch(stretch(new Set(), "a", "b"), "b", "c");
  expect([...down].sort()).toEqual(["a", "b", "c"]);
  expect([...stretch(down, "c", "b")].sort()).toEqual(["a", "b"]);
});
