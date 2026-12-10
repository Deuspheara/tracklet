/**
 * Writes `src/i18n/messages.gen.ts` from the translations in `i18n/` at the repository's root.
 * Fails when a language lacks a key or has other placeholders than English; `--check` also fails
 * when the file is out of date.
 */
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

type Message = string | Record<string, string>;

const path = (relative: string) => fileURLToPath(new URL(relative, import.meta.url));
const root = path("../../../i18n/");
const output = path("../src/i18n/messages.gen.ts");

const languages = readdirSync(root, { withFileTypes: true })
  .filter((entry) => entry.isDirectory())
  .map((entry) => entry.name)
  .sort((a, b) => Number(b === "en") - Number(a === "en") || a.localeCompare(b));

function read(language: string): Map<string, Message> {
  const all = new Map<string, Message>();
  const files = readdirSync(`${root}${language}`).filter((name) => name.endsWith(".json"));
  for (const file of files.sort()) {
    const messages: Record<string, Message> = JSON.parse(
      readFileSync(`${root}${language}/${file}`, "utf8"),
    );
    for (const [key, message] of Object.entries(messages)) {
      if (all.has(key)) throw new Error(`${language}/${file}: ${key} is defined twice`);
      all.set(key, message);
    }
  }
  return all;
}

const placeholders = (message: Message) => {
  const texts = typeof message === "string" ? [message] : Object.values(message);
  return [...new Set(texts.flatMap((text) => text.match(/\{\w+\}/g) ?? []))].sort().join(" ");
};

const english = read("en");
const problems: string[] = [];
const blocks = languages.map((language) => {
  const messages = language === "en" ? english : read(language);
  for (const key of messages.keys())
    if (!english.has(key)) problems.push(`${language}: ${key} is not in English`);
  const lines = [...english].map(([key, reference]) => {
    const message = messages.get(key);
    if (message === undefined) problems.push(`${language}: ${key} is missing`);
    else if (typeof message !== typeof reference)
      problems.push(
        `${language}: ${key} must be ${typeof reference === "string" ? "" : "a "}plural like English`,
      );
    else if (placeholders(message) !== placeholders(reference))
      problems.push(`${language}: ${key} has other placeholders than English`);
    else if (typeof message !== "string" && !message.other)
      problems.push(`${language}: ${key} has no "other" form`);
    return `    ${JSON.stringify(key)}: ${JSON.stringify(message)},`;
  });
  return `  ${JSON.stringify(language)}: {\n${lines.join("\n")}\n  },`;
});
if (problems.length) {
  console.error(problems.join("\n"));
  process.exit(1);
}

const generated = `// Written by scripts/i18n.ts from i18n/. Do not edit.
export const MESSAGES = {
${blocks.join("\n")}
} as const;
`;

if (process.argv.includes("--check")) {
  if (readFileSync(output, "utf8") !== generated) {
    console.error("messages.gen.ts is out of date: run `bun run i18n`");
    process.exit(1);
  }
} else {
  writeFileSync(output, generated);
}
