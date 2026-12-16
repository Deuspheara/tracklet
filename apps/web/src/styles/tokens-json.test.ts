/// <reference types="node" />
import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

// `tokens.json` is the Mac theme (`crates/ui/src/theme.rs`) as plain data. `bun run tokens` writes
// it and `bun scripts/tokens.ts --check` (part of `bun run check`) fails when it is out of date;
// this test checks its shape and that it carries the same values as `tokens.css`.
const json = JSON.parse(readFileSync("src/styles/tokens.json", "utf8")) as {
  light: Record<string, string>;
  dark: Record<string, string>;
  metrics: Record<string, number>;
};
const css = readFileSync("src/styles/tokens.css", "utf8");

describe("tokens.json", () => {
  it("names the same colours in light and dark", () => {
    expect(Object.keys(json.light)).toEqual(Object.keys(json.dark));
    expect(Object.keys(json.light).length).toBeGreaterThan(30);
  });

  it("carries the sizes and colours the stylesheet has", () => {
    expect(json.metrics["sidebar-w"]).toBe(244);
    expect(css).toContain(`--size-sidebar-w: ${json.metrics["sidebar-w"]}px;`);
    const [name, value] = Object.entries(json.light)[0] as [string, string];
    expect(css).toContain(`--t-${name.replaceAll("_", "-")}: ${value};`);
  });
});
