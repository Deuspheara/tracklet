/**
 * Error reporting, as the rest of the app sees it: `startErrorReporting` once at start,
 * `reportError` for an error the app caught, `reportRoutesFrom` to say which screen is shown.
 *
 * The server says where to report (`errorReporting`); a server that says nowhere (every
 * self-hosted one unless its owner sets a DSN) costs the page one small request, and the
 * reporter (`sentry.ts`, with the SDK) is never even loaded. Errors raised before it is ready
 * wait, a few of them, and are sent once it is.
 */
import { errorReporting } from "@/api/generated";
import { worthReporting } from "./worth-reporting";

type Send = (error: unknown, handled: boolean) => void;

/** Errors kept while the reporter loads. */
const EARLY_MAX = 5;

let send: Send | null = null;
let starting = true;
const early: { error: unknown; handled: boolean }[] = [];
let readPattern: () => string = () => "/";

/** Where `reportError` and the reporter read the shown screen's route pattern. */
export function reportRoutesFrom(read: () => string) {
  readPattern = read;
}

/** The shown screen's route pattern, such as `/$slug/issue/$identifier`. */
export const currentPattern = () => readPattern();

/**
 * Report an error. `handled`: the app caught it and goes on (a quarter are sent); otherwise it
 * stopped what was shown (all are sent).
 */
export function reportError(error: unknown, handled: boolean) {
  if (!worthReporting(error)) return;
  if (send) send(error, handled);
  else if (starting && early.length < EARLY_MAX) early.push({ error, handled });
}

export async function startErrorReporting() {
  const onError = (e: ErrorEvent) => reportError(e.error ?? e.message, false);
  const onRejection = (e: PromiseRejectionEvent) => reportError(e.reason, false);
  window.addEventListener("error", onError);
  window.addEventListener("unhandledrejection", onRejection);
  let reporter: Send | null = null;
  try {
    const { data } = await errorReporting({ throwOnError: true });
    if (data.dsn) {
      const { start } = await import("./sentry");
      // From here the SDK hears uncaught errors itself.
      window.removeEventListener("error", onError);
      window.removeEventListener("unhandledrejection", onRejection);
      reporter = start({ dsn: data.dsn, environment: data.environment });
    }
  } catch {
    // No reporting this time; the app works the same.
  } finally {
    window.removeEventListener("error", onError);
    window.removeEventListener("unhandledrejection", onRejection);
    starting = false;
  }
  send = reporter;
  for (const e of early.splice(0)) send?.(e.error, e.handled);
}
