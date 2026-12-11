/**
 * The phone apps' forms of the translations: Android string resources and an iOS strings file per
 * language for what the screens say, and a Kotlin table for what the code both apps share says.
 * A message that counts goes in the Kotlin table: the screens' resources hold none.
 */
type Message = string | Record<string, string>;
type Texts = Map<string, string>;

/** The keys of the other apps' files that the phone screens say too, in the same words. */
const ALSO = [
  "auth.email.title",
  "auth.email.label",
  "auth.email.submit",
  "auth.code.title",
  "auth.signIn",
];

/**
 * What the iOS share extension says. It does not link the shared code, so these words go to a
 * strings file of its own.
 */
const SHARE = "phone.share.";

const PLACEHOLDER = /\{\w+\}/g;
const PLACEHOLDER_ONLY = /^\{\w+\}$/;

/** `{name}` as the platforms write it, numbered in the order English has them. */
function formatted(text: string, english: string, kind: "s" | "@"): string {
  const names: string[] = english.match(PLACEHOLDER) ?? [];
  if (!names.length) return text;
  return text
    .replace(/%/g, "%%")
    .replace(PLACEHOLDER, (name) => `%${names.indexOf(name) + 1}$${kind}`);
}

const android = (text: string) =>
  text
    .replace(/\\/g, "\\\\")
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/['"]/g, "\\$&")
    .replace(/\n/g, "\\n")
    .replace(/^[@?]/, "\\$&");

const quoted = (text: string) =>
  `"${text.replace(/\\/g, "\\\\").replace(/"/g, '\\"').replace(/\n/g, "\\n")}"`;

const kotlin = (text: string) => quoted(text).replace(/\$/g, "\\$");

/** `phone.failure.notFound` is `failureNotFound`. */
const property = (key: string) =>
  key.replace(/^phone\./, "").replace(/\.(\w)/g, (_, letter: string) => letter.toUpperCase());

/** A text as a Kotlin string template that takes its placeholders from parameters. */
function template(text: string): string {
  const parts = text.split(/(\{\w+\})/);
  const body = parts.map((part, at) => {
    if (!PLACEHOLDER_ONLY.test(part)) return kotlin(part).slice(1, -1);
    const name = part.slice(1, -1);
    // Braces only where the next character would be read as part of the name.
    return /^[\p{L}\p{N}_]/u.test(parts[at + 1] ?? "") ? `\${${name}}` : `$${name}`;
  });
  return `"${body.join("")}"`;
}

const forms = (texts: string[]) =>
  `listOf(\n${texts.map((text) => `            ${text}`).join(",\n")}\n        )`;

/** One entry of `SharedWords`: a value, or a function when it holds placeholders or a count. */
function sharedWord(key: string, tables: Map<string, Message>[]): string {
  const messages = tables.map((table) => table.get(key) as Message);
  const english = messages[0]!;
  if (typeof english !== "string") {
    const form = (name: "one" | "other") =>
      forms(
        messages.map((message) =>
          template(
            (message as Record<string, string>)[name] ?? (message as Record<string, string>).other!,
          ),
        ),
      );
    return `    fun ${property(key)}(count: Int): String = counted(
        count,
        one = ${form("one")},
        other = ${form("other")}
    )`;
  }
  const names = (english.match(PLACEHOLDER) ?? []).map((name) => name.slice(1, -1));
  const head = names.length
    ? `fun ${property(key)}(${names.map((name) => `${name}: Any`).join(", ")}): String`
    : `val ${property(key)}: String get()`;
  return `    ${head} = spoken(
${messages.map((text) => `        ${template(text as string)}`).join(",\n")}
    )`;
}

export function phoneOutputs(
  mobile: string,
  languages: string[],
  tables: Map<string, Message>[],
  /** The keys of each `phone-<area>.json`, and of `phone-shared.json`. */
  keys: { screens: Map<string, Set<string>>; shared: Set<string> },
): [string, string][] {
  const only = (table: Map<string, Message>, wanted: Iterable<string>): Texts =>
    new Map(
      [...wanted].flatMap((key) => {
        const text = table.get(key);
        return typeof text === "string" ? [[key, text] as const] : [];
      }),
    );
  // Each area's words go to the Android feature of that name; iOS has one file for the app.
  const areas = [...keys.screens].map(
    ([area, own]) => [area, area === "auth" ? [...ALSO, ...own] : [...own]] as const,
  );
  const screens = areas.flatMap(([, wanted]) => wanted);
  const english = only(tables[0]!, screens);
  const outputs: [string, string][] = languages.flatMap((language, at) => {
    const values = language === "en" ? "values" : `values-${language}`;
    const androidFiles = areas.map(([area, wanted]): [string, string] => {
      const resources = [...only(tables[at]!, wanted)].map(
        ([key, text]) =>
          `    <string name="${key.replace(/\./g, "_")}">${android(formatted(text, english.get(key) ?? text, "s"))}</string>`,
      );
      return [
        `${mobile}feature/${area}/src/androidMain/res/${values}/strings_i18n.xml`,
        `<?xml version="1.0" encoding="utf-8"?>
<!-- Written by apps/web/scripts/i18n.ts from i18n/. Do not edit. -->
<resources>
${resources.join("\n")}
</resources>
`,
      ];
    });
    const lines = [...only(tables[at]!, screens)].map(
      ([key, text]) =>
        `${quoted(key)} = ${quoted(formatted(text, english.get(key) ?? text, "@"))};`,
    );
    return [
      ...androidFiles,
      [
        `${mobile}iosApp/Tracklet/${language}.lproj/Localizable.strings`,
        `/* Written by apps/web/scripts/i18n.ts from i18n/. Do not edit. */
${lines.join("\n")}
`,
      ],
    ] as [string, string][];
  });
  const share = [...keys.shared].filter((key) => key.startsWith(SHARE));
  languages.forEach((language, at) => {
    const lines = [...only(tables[at]!, share)].map(
      ([key, text]) => `${quoted(key)} = ${quoted(text)};`,
    );
    outputs.push([
      `${mobile}iosApp/ShareExtension/${language}.lproj/Localizable.strings`,
      `/* Written by apps/web/scripts/i18n.ts from i18n/. Do not edit. */
${lines.join("\n")}
`,
    ]);
  });
  const words = [...keys.shared]
    .filter((key) => !key.startsWith(SHARE))
    .map((key) => sharedWord(key, tables));
  outputs.push([
    `${mobile}core/presentation/src/commonMain/kotlin/app/tavren/tracklet/presentation/SharedWords.kt`,
    `// Written by apps/web/scripts/i18n.ts from i18n/. Do not edit.
package app.tavren.tracklet.presentation

internal val LANGUAGES = listOf(${languages.map(kotlin).join(", ")})

/** What the code both phone apps share says, in the device's language. */
// One entry a message: the table grows with the app.
@Suppress("TooManyFunctions", "LargeClass", "MaxLineLength")
object SharedWords {
${words.join("\n\n")}
}
`,
  ]);
  return outputs;
}
