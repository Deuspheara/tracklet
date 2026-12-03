/**
 * The `before_send` rules every Tracklet reporter shares (docs/sentry.md, "What leaves a
 * device"), proved by the table of cases the Rust filter runs too
 * (`crates/telemetry/tests/scrub_cases.json`). The browser app then keeps even less
 * (`filter.ts`).
 */
import type { ErrorEvent } from "@sentry/react";

/** Each rule sees what the earlier ones left. */
const RULES: [RegExp, string | ((run: string) => string)][] = [
  [/[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}/g, "[email]"],
  [/\b(bearer|basic)\s+\S+/gi, "$1 [token]"],
  [/\btl[a-z]*_[A-Za-z0-9_-]{16,}/g, "[token]"],
  [/eyJ[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+/g, "[token]"],
  // Hex and base64; a run without a digit is a name from the code.
  [/[A-Za-z0-9+/=_-]{32,}/g, (run) => (/\d/.test(run) ? "[secret]" : run)],
  // Query strings and fragments carry sign-in links, searches and codes.
  [/(https?:\/\/[^\s?#"'<>]*)[?#][^\s"'<>]*/g, "$1?[query]"],
  // Quoted text is what people wrote: a title, a name, a line of a description.
  [/"[^"\n]+"/g, '"[text]"'],
  [/“[^”\n]+”/g, "“[text]”"],
  [/«[^»\n]+»/g, "«[text]»"],
  // An apostrophe inside a word is not a quote. Backticks stay: they quote names from the code.
  [/(?<![\p{L}\p{N}])'[^'\n]+'(?![\p{L}\p{N}])/gu, "'[text]'"],
];

/** `text` with addresses, tokens, secrets, URL queries and quoted text masked. */
export function scrubText(text: string): string {
  let out = text;
  for (const [pattern, replacement] of RULES) {
    out =
      typeof replacement === "string"
        ? out.replace(pattern, replacement)
        : out.replace(pattern, replacement);
  }
  return out;
}

const KEPT_CONTEXTS = ["os", "runtime", "device", "app"];

/** The event with what may not leave removed and its texts masked. Fields not named stay. */
export function scrubEvent(event: ErrorEvent): ErrorEvent {
  const {
    request: _request,
    user: _user,
    extra: _extra,
    breadcrumbs: _breadcrumbs,
    server_name: _serverName,
    ...out
  } = event;
  if (typeof out.message === "string") out.message = scrubText(out.message);
  if (out.logentry) {
    const { message, formatted, params } = out.logentry as {
      message?: string;
      formatted?: string;
      params?: unknown[];
    };
    out.logentry = {
      ...out.logentry,
      ...(message === undefined ? {} : { message }),
      ...(formatted === undefined ? {} : { formatted: scrubText(formatted) }),
      ...(params === undefined
        ? {}
        : { params: params.map((p) => (typeof p === "string" ? scrubText(p) : p)) }),
    };
  }
  if (out.tags) {
    out.tags = Object.fromEntries(
      Object.entries(out.tags).map(([k, v]) => [k, typeof v === "string" ? scrubText(v) : v]),
    );
  }
  if (out.contexts) {
    const kept = Object.entries(out.contexts).filter(([name]) => KEPT_CONTEXTS.includes(name));
    out.contexts = Object.fromEntries(
      kept.map(([name, context]) => {
        if (name !== "device" || !context) return [name, context];
        const { name: _deviceName, ...device } = context;
        return [name, device];
      }),
    );
  }
  if (out.exception?.values) {
    out.exception = {
      ...out.exception,
      values: out.exception.values.map((e) =>
        e.value === undefined ? e : { ...e, value: scrubText(e.value) },
      ),
    };
  }
  return out;
}
