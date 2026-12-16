/**
 * Writes `src/styles/tokens.css` from the desktop app's theme (`crates/ui/src/theme.rs`), so that
 * both apps share one source of colour and size, and the same values as `tokens.json` (plain data
 * for tools and for the Mac/web comparison, `docs/look-mac-web.md`). `--check` fails when either
 * file is out of date.
 */
import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const path = (relative: string) => fileURLToPath(new URL(relative, import.meta.url));
const source = readFileSync(path("../../../crates/ui/src/theme.rs"), "utf8");
const output = path("../src/styles/tokens.css");
const jsonOutput = path("../src/styles/tokens.json");

/** Names kept only for older desktop code. */
const ALIASES = new Set(["bg", "surface", "hover", "selected", "border", "muted", "faint"]);

const hex = (value: string) => `#${value.padStart(6, "0")}`;
const alpha = (value: string, a: string) =>
  `rgb(${[0, 2, 4].map((i) => Number.parseInt(value.padStart(6, "0").slice(i, i + 2), 16)).join(" ")} / ${a})`;

/** The text of one palette function, `pub fn dark()` or `pub fn light()`. */
function palette(mode: "dark" | "light"): Map<string, string> {
  const body = source.split(`pub fn ${mode}() -> Theme {`)[1]?.split("spacing: SPACING")[0];
  if (!body) throw new Error(`theme.rs has no ${mode} palette`);
  const locals = new Map<string, string>();
  const colour = (expression: string): string => {
    const solid = expression.match(/^c\(0x([0-9a-f]+)\)$/i);
    if (solid?.[1]) return hex(solid[1]);
    const translucent = expression.match(/^ca\(0x([0-9a-f]+), ([0-9.]+)\)$/i);
    if (translucent?.[1] && translucent[2]) return alpha(translucent[1], translucent[2]);
    const local = locals.get(expression);
    if (local) return local;
    throw new Error(`cannot read the colour "${expression}" (${mode})`);
  };
  for (const [, name, value] of body.matchAll(/let (\w+) = (c\(0x[0-9a-f]+\));/gi)) {
    locals.set(name as string, colour(value as string));
  }
  // `let (a, b) = (c(..), ca(..));`, however rustfmt broke it over lines.
  for (const [, names, values] of body.matchAll(/let \(([\w,\s]+)\) =\s*\(([\s\S]+?)\);/g)) {
    const calls = (values as string).match(/ca?\(0x[0-9a-f]+(?:, [0-9.]+)?\)/gi) ?? [];
    for (const [i, name] of (names as string).split(",").entries()) {
      if (name.trim()) locals.set(name.trim(), colour(calls[i] as string));
    }
  }
  const colours = new Map<string, string>();
  const block = body.split("colors: Colors {")[1]?.split("},")[0] ?? "";
  for (const line of block.split("\n")) {
    const field = line.trim().match(/^(\w+)(?:: (.+))?,$/);
    if (!field?.[1] || ALIASES.has(field[1])) continue;
    colours.set(field[1], colour(field[2] ?? field[1]));
  }
  if (colours.size < 30) throw new Error(`only ${colours.size} colours found (${mode})`);
  return colours;
}

/** `pub const NAME: f32 = 1.;` lines of the `metrics` module. */
function metrics(): [string, string][] {
  const found = [...source.matchAll(/pub const (\w+): f32 = ([0-9.]+);/g)];
  return found.map(([, name, value]) => [
    (name as string).toLowerCase().replaceAll("_", "-"),
    `${Number(value)}px`,
  ]);
}

const declarations = (entries: Iterable<[string, string]>, prefix: string) =>
  [...entries]
    .map(([name, value]) => `  --${prefix}${name.replaceAll("_", "-")}: ${value};`)
    .join("\n");

const css = `/* Generated from crates/ui/src/theme.rs by scripts/tokens.ts. Do not edit. */
:root {
${declarations(palette("light"), "t-")}
${declarations(metrics(), "size-")}
}

.dark {
${declarations(palette("dark"), "t-")}
}
`;

/** The same palettes and sizes as plain data: `{ light: {name: "#hex"}, dark: {...}, metrics: {name: px} }`. */
const json = `${JSON.stringify(
  {
    source: "crates/ui/src/theme.rs",
    light: Object.fromEntries(palette("light")),
    dark: Object.fromEntries(palette("dark")),
    metrics: Object.fromEntries(metrics().map(([name, value]) => [name, Number.parseFloat(value)])),
  },
  null,
  2,
)}\n`;

if (process.argv.includes("--check")) {
  if (readFileSync(output, "utf8") !== css) {
    console.error("tokens.css is out of date: run `bun run tokens`");
    process.exit(1);
  }
  if (readFileSync(jsonOutput, "utf8") !== json) {
    console.error("tokens.json is out of date: run `bun run tokens`");
    process.exit(1);
  }
} else {
  writeFileSync(output, css);
  writeFileSync(jsonOutput, json);
  console.log("wrote src/styles/tokens.css and tokens.json");
}
