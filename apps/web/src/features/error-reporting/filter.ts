/**
 * What of an error report may leave the browser, and how many (the Sentry plan, section 1).
 * Plain functions, tested without a browser; `sentry.ts` puts them in `beforeSend`.
 *
 * A report is rebuilt from an allowlist, not trimmed: what the SDK adds later stays out unless
 * named here. Its address is the screen's route pattern (`/app/$slug/issue/$identifier`), never
 * the address in the bar, whose hash may hold a sign-in link. Texts are masked first by the rules
 * every reporter shares (`scrub.ts`).
 */
import type { ErrorEvent, Exception, StackFrame } from "@sentry/react";
import { ApiError } from "@/api/errors";
import { scrubEvent } from "./scrub";

/** Share of handled errors sent; unhandled ones are all sent. */
export const HANDLED_RATE = 0.25;
/** Reports of one kind sent per hour by one tab. */
export const PER_KIND_PER_HOUR = 10;
const HOUR_MS = 60 * 60 * 1000;

/** Where the error happened, as far as a report may say. */
export interface Place {
  /** `https://tracklet.example` */
  origin: string;
  /** `/app/$slug/issue/$identifier`: the route pattern under the app's base. */
  pattern: string;
  /** `navigator.userAgent`, of which only browser and system names and major versions are kept. */
  userAgent: string;
}

/**
 * Whether an error is the page's own bug. A refused or failed request is not: the server reports
 * its own failures, and a lost connection is no bug. Nor is a request the page gave up on.
 */
export function worthReporting(error: unknown): boolean {
  if (error instanceof ApiError) return false;
  // A `DOMException`, which is not an `Error` everywhere.
  const name = typeof error === "object" && error !== null && "name" in error ? error.name : null;
  if (name === "AbortError") return false;
  return true;
}

/** What `beforeSend` needs besides the report. */
export interface Judge {
  place: () => Place;
  random: () => number;
  now: () => number;
  throttle: Throttle;
}

/** The report to send, cleaned, or `null` when none is sent. */
export function judge(event: ErrorEvent, original: unknown, j: Judge): ErrorEvent | null {
  if (!worthReporting(original)) return null;
  if (!sampled(event, j.random())) return null;
  const out = prepare(event, j.place());
  return j.throttle.allow(kindOf(out), j.now()) ? out : null;
}

/** Whether the report is of an error nothing caught (all sent) rather than one handled. */
export function isUnhandled(event: ErrorEvent): boolean {
  return event.exception?.values?.some((v) => v.mechanism?.handled === false) ?? false;
}

/** Sampling: every unhandled error, a quarter of handled ones. `random` is in [0, 1). */
export function sampled(event: ErrorEvent, random: number): boolean {
  return isUnhandled(event) || random < HANDLED_RATE;
}

/** What makes two reports the same kind: the error's type and where it was thrown. */
export function kindOf(event: ErrorEvent): string {
  const top = event.exception?.values?.at(-1);
  const frame = top?.stacktrace?.frames?.at(-1);
  const at = frame ? `${frame.filename}:${frame.lineno}:${frame.colno}` : (top?.value ?? "");
  return `${top?.type ?? event.message ?? ""}@${at}`;
}

/** At most `PER_KIND_PER_HOUR` reports of a kind in any hour. */
export class Throttle {
  private readonly sent = new Map<string, number[]>();

  allow(kind: string, now: number): boolean {
    const recent = (this.sent.get(kind) ?? []).filter((at) => now - at < HOUR_MS);
    if (recent.length >= PER_KIND_PER_HOUR) {
      this.sent.set(kind, recent);
      return false;
    }
    recent.push(now);
    this.sent.set(kind, recent);
    return true;
  }
}

/** The report as it may leave: the shared rules, then the browser app's allowlist. */
export const prepare = (event: ErrorEvent, place: Place) => clean(scrubEvent(event), place);

/** Only the fields named here. Texts are scrubbed before (`prepare`). */
export function clean(event: ErrorEvent, place: Place): ErrorEvent {
  const out: ErrorEvent = {
    type: undefined,
    event_id: event.event_id,
    timestamp: event.timestamp,
    platform: event.platform,
    level: event.level,
    release: event.release,
    environment: event.environment,
    sdk: event.sdk,
    transaction: place.pattern,
    request: { url: `${place.origin}${place.pattern}` },
    contexts: browserContexts(place.userAgent),
    // Needed to find the source maps by the files' debug ids.
    debug_meta: event.debug_meta,
    breadcrumbs: [],
  };
  if (event.message !== undefined) out.message = event.message;
  if (event.exception?.values) {
    out.exception = { values: event.exception.values.map(cleanException) };
  }
  return out;
}

function cleanException(e: Exception): Exception {
  const out: Exception = { type: e.type };
  if (e.value !== undefined) out.value = e.value;
  if (e.mechanism) out.mechanism = { type: e.mechanism.type, handled: e.mechanism.handled };
  const frames = e.stacktrace?.frames;
  if (frames) out.stacktrace = { frames: frames.map(cleanFrame) };
  return out;
}

/** Code positions only: no variables, no source lines. */
function cleanFrame(f: StackFrame): StackFrame {
  const out: StackFrame = {};
  if (f.filename !== undefined) out.filename = stripQuery(f.filename);
  if (f.abs_path !== undefined) out.abs_path = stripQuery(f.abs_path);
  if (f.function !== undefined) out.function = f.function;
  if (f.module !== undefined) out.module = f.module;
  if (f.lineno !== undefined) out.lineno = f.lineno;
  if (f.colno !== undefined) out.colno = f.colno;
  if (f.in_app !== undefined) out.in_app = f.in_app;
  return out;
}

const stripQuery = (url: string) => url.replace(/[?#].*$/, "");

/** Browser and system names with major versions, read from the user agent. */
export function browserContexts(ua: string): ErrorEvent["contexts"] {
  const contexts: NonNullable<ErrorEvent["contexts"]> = {};
  const browser = browserOf(ua);
  if (browser) contexts.browser = browser;
  const os = osOf(ua);
  if (os) contexts.os = { name: os };
  return contexts;
}

function browserOf(ua: string): { name: string; version: string } | null {
  const tests: [string, RegExp][] = [
    ["Edge", /Edg\/(\d+)/],
    ["Opera", /OPR\/(\d+)/],
    ["Firefox", /Firefox\/(\d+)/],
    ["Chrome", /Chrome\/(\d+)/],
    ["Safari", /Version\/(\d+)[.\d]* (?:Mobile\/\S+ )?Safari\//],
  ];
  for (const [name, pattern] of tests) {
    const version = pattern.exec(ua)?.[1];
    if (version) return { name, version };
  }
  return null;
}

function osOf(ua: string): string | null {
  if (/iPhone|iPad|iPod/.test(ua)) return "iOS";
  if (/Android/.test(ua)) return "Android";
  if (/Mac OS X/.test(ua)) return "macOS";
  if (/Windows/.test(ua)) return "Windows";
  if (/CrOS/.test(ua)) return "ChromeOS";
  if (/Linux/.test(ua)) return "Linux";
  return null;
}
