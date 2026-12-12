/// <reference types="node" />
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";

// A colour or variable that does not exist fails silently: no CSS, no error. This finds them.

// Read from disk: vitest hands back stylesheets empty, `?raw` included.
const files = (readdirSync("src", { recursive: true }) as string[])
  .filter((name) => /\.(tsx?|css)$/.test(name) && !/\.(test|gen)\./.test(name))
  .map((name) => ({ name, text: readFileSync(join("src", name), "utf8") }));
const css = files
  .filter((file) => file.name.endsWith(".css"))
  .map((file) => file.text)
  .join("\n");
const code = files.filter((file) => !file.name.endsWith(".css"));

const all = (text: string, pattern: RegExp) =>
  Array.from(text.matchAll(pattern), (m) => m[1] ?? "");

/** Set while the app runs: by Base UI on its popups. */
const RUNTIME = ["--available-height", "--anchor-width", "--transform-origin"];

const PREFIX =
  "(?:bg|text|border|ring|fill|stroke|outline|divide|decoration|caret|accent|from|via|to)";
/** What follows those prefixes and is not a colour. */
const NOT_A_COLOR =
  /^(transparent|current|inherit|white|black|none|clip-.*|xs|sm|base|lg|left|right|center|start|end|wrap|nowrap|balance|pretty|ellipsis|solid|dashed|dotted|hidden|collapse|separate|inset|[trblxy](-.*)?|offset-.*)$/;

describe("theme", () => {
  it("defines every CSS variable the app reads", () => {
    const defined = new Set([
      ...files.flatMap((file) => all(file.text, /["']?(--[\w-]+)["']?\s*:/g)),
      ...RUNTIME,
    ]);
    const missing = files.flatMap((file) =>
      all(file.text, /(?:var\(|-\()(--[\w-]+)(?![\w$-])/g)
        .filter((name) => !defined.has(name))
        .map((name) => `${file.name}: ${name}`),
    );
    expect(missing).toEqual([]);
  });

  it("has a theme colour for every colour class", () => {
    const colors = new Set(all(css, /--color-([\w-]+)\s*:/g));
    const sizes = new Set(all(css, /--text-([\w-]+)\s*:/g));
    const utility = new RegExp(`^(${PREFIX})-([a-z][\\w-]*?)(?:/[\\w.]+)?!?$`);
    const missing = code.flatMap((file) => {
      const lines = file.text.split("\n").filter((line) => !/^\s*(\/\/|\/?\*)/.test(line));
      return all(lines.join("\n"), /["'`]([^"'`\n]*)["'`]/g)
        .flatMap((literal) => literal.split(/\s+/))
        .filter((token) => {
          const [, prefix, name] = utility.exec(token.split(":").pop() ?? "") ?? [];
          if (!name || colors.has(name) || NOT_A_COLOR.test(name)) return false;
          return !(prefix === "text" && sizes.has(name)) && !css.includes(`.${prefix}-${name}`);
        })
        .map((token) => `${file.name}: ${token}`);
    });
    expect(missing).toEqual([]);
  });
});
