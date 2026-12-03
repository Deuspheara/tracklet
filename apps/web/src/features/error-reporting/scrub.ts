/**
 * What is left of a message before it leaves for Sentry: the rules every Tracklet reporter shares
 * (docs/sentry.md), proved by `crates/telemetry/tests/scrub_cases.json`. Order matters: each rule
 * sees what the earlier ones left.
 */

/** The longest text kept, in characters (code points, as the server counts them). */
export const MAX_CHARS = 200;

const RULES: [RegExp, string | ((...m: string[]) => string)][] = [
  // Query strings and fragments carry sign-in links, searches and codes.
  [/(https?:\/\/[^\s?#"'<>]*)[?#][^\s"'<>]*/g, "$1?[query]"],
  [/[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}/g, "[email]"],
  [/\b(bearer)\s+\S+/gi, "$1 [token]"],
  [/eyJ[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+/g, "[token]"],
  [/[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}/gi, "[id]"],
  [/[A-Za-z0-9_+=-]{24,}/g, (run) => (/[A-Za-z]/.test(run) && /\d/.test(run) ? "[token]" : run)],
  [/\b\d{6,}\b/g, "[number]"],
  // Quoted text is what people wrote: a title, a name, a line of a description.
  [/"[^"\n]+"/g, '"[text]"'],
  [/“[^”\n]+”/g, "“[text]”"],
  [/‘[^’\n]+’/g, "‘[text]’"],
  [/`[^`\n]+`/g, "`[text]`"],
  // An apostrophe inside a word is not a quote.
  [/(?<![\p{L}\p{N}])'[^'\n]+'(?![\p{L}\p{N}])/gu, "'[text]'"],
];

/** `text` with addresses, tokens, ids, codes and quoted text masked, and cut to `MAX_CHARS`. */
export function scrub(text: string): string {
  let out = text;
  for (const [pattern, replacement] of RULES) {
    out =
      typeof replacement === "string"
        ? out.replace(pattern, replacement)
        : out.replace(pattern, replacement);
  }
  const chars = Array.from(out);
  return chars.length > MAX_CHARS ? `${chars.slice(0, MAX_CHARS - 1).join("")}…` : out;
}
