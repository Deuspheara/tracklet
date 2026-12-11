/**
 * The web app's words, in the browser's language or else English. Translations live in `i18n/` at
 * the repository's root; the language is fixed when the page loads.
 */
import { MESSAGES } from "./messages.gen";

export type Language = keyof typeof MESSAGES;
export type Key = keyof (typeof MESSAGES)["en"];
type Params = Record<string, string | number>;

const known = (code: string): code is Language => Object.hasOwn(MESSAGES, code);

/** The first of the reader's languages that there are words for: `fr-CA` reads French. */
export function pickLanguage(preferred: readonly string[]): Language {
  for (const tag of preferred) {
    const code = tag.toLowerCase().split("-")[0] ?? "";
    if (known(code)) return code;
  }
  return "en";
}

export const language = pickLanguage(globalThis.navigator?.languages ?? []);

/** Where dates and numbers are written: `english` for English readers, else their language. */
export const locale = (english = "en-US") => (language === "en" ? english : language);

export function translate(to: Language, key: Key, params: Params = {}): string {
  // Widened: with no plural in the files, the generated types say every message is a string.
  const message = MESSAGES[to][key] as string | Record<string, string>;
  const text =
    typeof message === "string"
      ? message
      : (message[new Intl.PluralRules(to).select(Number(params.count))] ?? message.other ?? "");
  return text.replace(/\{(\w+)\}/g, (whole, name) => String(params[name] ?? whole));
}

export const t = (key: Key, params?: Params) => translate(language, key, params);
