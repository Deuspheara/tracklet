/**
 * Account and workspace administration (`/api/web/core`): invitations, tokens, agents, webhooks,
 * GitHub, upload links. These answer plain JSON, which each caller checks with a schema.
 */
import type { z } from "zod";
import { ApiError } from "./api-error";

type Method = "GET" | "POST" | "PUT" | "PATCH" | "DELETE";

export const core = <T>(method: Method, path: string, schema: z.ZodType<T>, body?: unknown) =>
  web(method, `/core${path}`, schema, body);

/** The same, for any path under `/api/web`. */
export async function web<T>(
  method: Method,
  path: string,
  schema: z.ZodType<T>,
  body?: unknown,
): Promise<T> {
  let response: Response;
  try {
    response = await fetch(`${window.location.origin}/api/web${path}`, {
      method,
      credentials: "same-origin",
      headers: {
        "x-tracklet-web": "1",
        ...(body !== undefined && { "content-type": "application/json" }),
      },
      body: body === undefined ? undefined : JSON.stringify(body),
    });
  } catch {
    throw ApiError.from(null);
  }
  const answer: unknown = await response.json().catch(() => null);
  if (!response.ok) throw ApiError.from(answer, response.status);
  return schema.parse(answer);
}
