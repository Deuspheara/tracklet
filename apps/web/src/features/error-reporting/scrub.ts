/**
 * The `before_send` rules every Tracklet reporter shares (docs/sentry.md, "What leaves a
 * device"), proved by the table of cases the Rust filter runs too
 * (`crates/telemetry/tests/scrub_cases.json`). The browser app then keeps even less
 * (`filter.ts`).
 */
import type { ErrorEvent } from "@sentry/react";

// The rules of docs/sentry.md ("Masked"), in its order; the Rust filter has the same
// (`crates/telemetry/src/errors.rs`). Each rule sees what the earlier ones left.
const URL_USERINFO = /\b([a-z][a-z0-9+.-]*:\/\/)[^\s/@:]+:[^\s/@]*@/gi;
const URL_QUERY = /\b([a-z][a-z0-9+.-]*:\/\/[^\s?#"'<>]*)[?#][^\s"'<>]*/gi;
const BEARER = /\b(bearer|basic)\s+\S+/gi;
const SECRET_VALUE =
  /\b([a-z_-]*(?:token|secret|password|passwd|pwd|apikey|api_key|key|signature|sig|code|auth|authorization|credential|session|cookie)s?)=[^\s&,;"'<>)]+/gi;
const KNOWN_TOKEN = new RegExp(
  [
    // Tracklet's own: `tl…_`, agents, personal keys, invitations, sign-in mails, Slack and
    // GitHub connections.
    "\\b(?:(?:tl[a-z]*|agt|pat|inv|ml|slk|ghc)_[A-Za-z0-9_\\-]{16,}",
    "|gh[pousr]_[A-Za-z0-9]{16,}|github_pat_[A-Za-z0-9_]{16,}|glpat-[A-Za-z0-9_\\-]{16,}",
    "|xox[abeprs]-[A-Za-z0-9\\-]{8,}|sntry[su]_[A-Za-z0-9+/=_\\-]{16,}|sk-ant-[A-Za-z0-9_\\-]{16,}",
    "|eyJ[A-Za-z0-9_\\-]+\\.[A-Za-z0-9_\\-]+\\.[A-Za-z0-9_\\-]+)",
  ].join(""),
  "g",
);
const EMAIL = /[A-Za-z0-9._%+-]+@[A-Za-z0-9-]+(?:\.[A-Za-z0-9-]+)*\.[A-Za-z]{2,}/g;
const IPV4 = /\b(?:\d{1,3}\.){3}\d{1,3}\b/g;
const IPV6 = /\b(?:[0-9A-Fa-f]{1,4}:){3,7}[0-9A-Fa-f]{1,4}\b/g;
/** A run of letters, digits and colons: where a shortened address (`::`) is looked for. */
const COLONS = /[0-9A-Za-z_:]+/g;
const PG_DETAIL = /\(([^()\n]*)\)=\([^()\n]*\)/g;
const DOUBLE_QUOTED = /"[^"\n]+"/g;
const CURLY_DOUBLE = /\u201c[^\u201d\n]+\u201d/g;
const GUILLEMETS = /\u00ab[^\u00bb\n]+\u00bb/g;
// The closing ’ is also the apostrophe: one followed by a letter (don’t) is inside the text.
const CURLY_SINGLE = /\u2018(?:[^\u2019\n]|\u2019[\p{L}\p{N}])+\u2019/gu;
const LONG_RUN = /[A-Za-z0-9+/=_-]{32,}/g;
const UUID = /[0-9A-Fa-f]{8}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{12}/g;

/**
 * `run` with a shortened IPv6 address in it masked. One without a digit is left: it reads as a
 * path in code (`Add::add`).
 */
function shortenedIpv6(run: string): string {
  if (!run.includes("::")) return run;
  // Words before it (`peer:`), and a colon after it that ends the phrase.
  let from = 0;
  for (let colon = run.indexOf(":"); colon >= 0; colon = run.indexOf(":", from)) {
    if (/^[0-9A-Fa-f]*$/.test(run.slice(from, colon))) break;
    from = colon + 1;
  }
  const to = run.endsWith(":") && !run.endsWith("::") ? run.length - 1 : run.length;
  const halves = run.slice(from, to).split("::");
  const groups = halves.flatMap((half) => (half ? half.split(":") : []));
  const address =
    halves.length === 2 &&
    groups.length <= 7 &&
    groups.every((group) => /^[0-9A-Fa-f]{1,4}$/.test(group)) &&
    groups.some((group) => /[0-9]/.test(group));
  return address ? `${run.slice(0, from)}[ip]${run.slice(to)}` : run;
}

/**
 * `text` with URL credentials, queries and fragments, tokens, `name=value` secrets, addresses,
 * Postgres key details, quoted text and long secrets masked. UUIDs stay, as ids; text between
 * backticks stays, as names from the code.
 */
export function scrubText(text: string): string {
  const masked = text
    .replace(URL_USERINFO, "$1[secret]@")
    .replace(URL_QUERY, "$1?[query]")
    .replace(BEARER, "$1 [token]")
    .replace(SECRET_VALUE, "$1=[token]")
    .replace(KNOWN_TOKEN, "[token]")
    .replace(EMAIL, "[email]")
    .replace(IPV4, "[ip]")
    .replace(COLONS, shortenedIpv6)
    .replace(IPV6, "[ip]")
    .replace(PG_DETAIL, "($1)=([text])")
    .replace(DOUBLE_QUOTED, '"[text]"')
    .replace(CURLY_DOUBLE, "\u201c[text]\u201d")
    .replace(GUILLEMETS, "\u00ab[text]\u00bb")
    .replace(CURLY_SINGLE, "\u2018[text]\u2019");
  return singleQuoted(masked).replace(LONG_RUN, longRun);
}

const isWord = (c: string | undefined) => c !== undefined && /[\p{L}\p{N}]/u.test(c);

/**
 * `'…'` on one line whose quotes do not touch a letter or digit outside: an apostrophe inside a
 * word (can't) is not a quote.
 */
function singleQuoted(text: string): string {
  let out = "";
  let done = 0;
  let from = 0;
  for (;;) {
    const open = text.indexOf("'", from);
    if (open < 0) break;
    from = open + 1;
    if (isWord(text[open - 1])) continue;
    const end = text.indexOf("\n", open + 1);
    const lineEnd = end < 0 ? text.length : end;
    let close = -1;
    for (let i = text.indexOf("'", open + 2); i >= 0 && i < lineEnd; i = text.indexOf("'", i + 1)) {
      if (!isWord(text[i + 1])) {
        close = i;
        break;
      }
    }
    if (close >= 0) {
      out += `${text.slice(done, open)}'[text]'`;
      done = close + 1;
      from = close + 1;
    }
  }
  return done === 0 ? text : out + text.slice(done);
}

/**
 * A run of hex or base64 characters: each piece between UUIDs, less the separators at its ends
 * (`/`, `-`, `_`), is a secret when it is 32 or more characters with a digit (a run without one
 * is a name from the code).
 */
function longRun(run: string): string {
  let out = "";
  let at = 0;
  for (const uuid of run.matchAll(UUID)) {
    out += piece(run.slice(at, uuid.index));
    out += uuid[0];
    at = uuid.index + uuid[0].length;
  }
  return out + piece(run.slice(at));
}

function piece(text: string): string {
  const core = text.replace(/^[/_-]+/, "").replace(/[/_-]+$/, "");
  if (core.length < 32 || !/\d/.test(core)) return text;
  const start = text.length - text.replace(/^[/_-]+/, "").length;
  return `${text.slice(0, start)}[secret]${text.slice(start + core.length)}`;
}

// `rust` is what the Rust SDK calls the runtime.
const KEPT_CONTEXTS = ["os", "runtime", "rust", "device", "app"];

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
