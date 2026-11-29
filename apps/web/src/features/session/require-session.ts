import type { QueryClient } from "@tanstack/react-query";
import { redirect } from "@tanstack/react-router";
import { errorStatus } from "@/api/errors";
import { appPath } from "@/lib/paths";
import { sessionQuery } from "./session";

/** The session, or a redirect to sign in that remembers where the person was going. */
export async function requireSession(client: QueryClient) {
  try {
    return await client.ensureQueryData(sessionQuery());
  } catch (error) {
    if (errorStatus(error) !== 401) throw error;
    const next = appPath(window.location.pathname) + window.location.search;
    throw redirect({ to: "/sign-in", search: next === "/" ? {} : { next } });
  }
}
