import { describe, expect, it } from "vitest";
import { shares } from "./shares";

describe("shares of a cycle", () => {
  const part = (kind: number, issues: number) => ({
    key: `status:${kind}:x`,
    value: issues,
    issues,
  });
  const bar = (name: string, parts: ReturnType<typeof part>[]) => ({
    key: `assignee:${name}`,
    name,
    value: 0,
    issues: 0,
    parts,
  });

  it("counts done against all but canceled, the busiest first", () => {
    const found = shares([
      bar("ada", [part(3, 1), part(4, 5)]),
      bar("alan", [part(2, 2), part(3, 1)]),
      bar("gone", [part(4, 1)]),
    ]);
    expect(found.map((s) => [s.name, s.done, s.total])).toEqual([
      ["alan", 1, 3],
      ["ada", 1, 1],
    ]);
  });
});
