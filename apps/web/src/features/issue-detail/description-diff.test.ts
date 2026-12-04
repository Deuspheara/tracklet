import { expect, test } from "vitest";
import { numberLines } from "./description-diff";

test("each line of a change keeps its numbers before and after", () => {
  const lines = numberLines({
    old_start: 3,
    old_lines: 3,
    new_start: 3,
    new_lines: 3,
    lines: [
      { change: "kept", text: "a" },
      { change: "removed", text: "b" },
      { change: "added", text: "B" },
      { change: "kept", text: "c" },
    ],
  });
  expect(lines.map((l) => [l.change, l.old, l.new])).toEqual([
    ["kept", 3, 3],
    ["removed", 4, null],
    ["added", null, 4],
    ["kept", 5, 5],
  ]);
});
