/**
 * Writes the files the apps read from the translations in `i18n/` at the repository's root:
 * `src/i18n/messages.gen.ts` for the web app, `crates/desktop/src/i18n/messages_gen.rs` for the
 * Mac app (`crates/ui/src/i18n/messages_gen.rs` for `mac-ui.json`, its shared controls), `crates/server/src/i18n/messages_gen.rs` for the server's mails and the phone apps'
 * files (i18n_phone.ts). Files named `mac-*.json`, `server-*.json` or `phone-*.json` hold words
 * only that one says. Fails when a language lacks a
 * key or has other placeholders than English; `--check` also fails when a file is out of date.
 */
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { phoneOutputs } from "./i18n_phone";
import { rustMessages } from "./i18n_rust";

type Message = string | Record<string, string>;

const path = (relative: string) => fileURLToPath(new URL(relative, import.meta.url));
const root = path("../../../i18n/");
const output = path("../src/i18n/messages.gen.ts");
const rustOutput = path("../../../crates/desktop/src/i18n/messages_gen.rs");
const uiOutput = path("../../../crates/ui/src/i18n/messages_gen.rs");
const serverOutput = path("../../../crates/server/src/i18n/messages_gen.rs");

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
const keysOf = (wanted: (name: string) => boolean) =>
  new Set<string>(
    readdirSync(`${root}en`)
      .filter((name) => name.endsWith(".json") && wanted(name))
      .flatMap((name) => Object.keys(JSON.parse(readFileSync(`${root}en/${name}`, "utf8")))),
  );
const macOnly = keysOf((name) => name.startsWith("mac-"));
const phoneOnly = keysOf((name) => name.startsWith("phone-"));
// The shared files the Mac app reads too. The others stay out, so web work leaves its file alone.
const macReads = keysOf(
  (name) => (name.startsWith("mac-") && name !== "mac-ui.json") || name === "auth.json",
);
// Lines the Mac app says in the web app's words: activity, and what each connection does.
for (const key of keysOf((name) => name === "issues.json" || name === "integrations.json"))
  if (/^(feed\.(what\.|moved$)|issue\.cycleNumber$|integrations\.summary\.)/.test(key))
    macReads.add(key);
// The name of an erased account.
macReads.add("chrome.deletedUser");
const uiOnly = keysOf((name) => name === "mac-ui.json");
const serverOnly = keysOf((name) => name.startsWith("server-"));
const tables = languages.map((language) => (language === "en" ? english : read(language)));
const problems: string[] = [];
const blocks = languages.map((language, at) => {
  const messages = tables[at]!;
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
  const web = lines.filter((_, line) => {
    const key = [...english.keys()][line]!;
    return !macOnly.has(key) && !serverOnly.has(key) && !phoneOnly.has(key);
  });
  return `  ${JSON.stringify(language)}: {\n${web.join("\n")}\n  },`;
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

const only = (keys: Set<string>) =>
  tables.map((table) => new Map([...table].filter(([key]) => keys.has(key))));

const outputs: [string, string][] = [
  [output, generated],
  [rustOutput, rustMessages(languages, only(macReads))],
  [uiOutput, rustMessages(languages, only(uiOnly))],
  [serverOutput, rustMessages(languages, only(serverOnly))],
  ...phoneOutputs(path("../../mobile/"), languages, tables, {
    screens: new Map(
      readdirSync(`${root}en`)
        // Sorted: Linux and macOS list a folder in different orders, which would move the lines.
        .sort()
        .map((name) => /^phone-(?!shared\.)(.+)\.json$/.exec(name))
        .flatMap((found) =>
          found ? [[found[1]!, keysOf((name) => name === found[0])] as const] : [],
        ),
    ),
    shared: keysOf((name) => name === "phone-shared.json"),
  }),
];
if (process.argv.includes("--check")) {
  const stale = outputs.filter(
    ([file, text]) => !existsSync(file) || readFileSync(file, "utf8") !== text,
  );
  if (stale.length) {
    console.error(`${stale.map(([file]) => file).join(", ")} out of date: run \`bun run i18n\``);
    process.exit(1);
  }
} else {
  for (const [file, text] of outputs) {
    mkdirSync(dirname(file), { recursive: true });
    writeFileSync(file, text);
  }
}
