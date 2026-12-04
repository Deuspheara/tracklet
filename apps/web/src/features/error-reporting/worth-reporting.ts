/**
 * Which errors are worth a report. Its own file: the app loads it at start, and the rest of the
 * reporter (`filter.ts`, `scrub.ts`, the SDK) only with a DSN.
 */
import { ApiError } from "@/api/errors";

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
