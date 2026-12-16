/** The Mac app signs in through the browser: it sends a challenge, the server answers a code. */
import { z } from "zod";
import { ApiError } from "@/api/api-error";

/** 32 bytes in base64url, as the Mac app writes its challenge. */
export const CHALLENGE = /^[A-Za-z0-9_-]{43}$/;

const grant = z.object({ code: z.string().regex(/^[A-Za-z0-9._~-]+$/) });

export const appAddress = (code: string) => `tracklet://signin/${code}`;

export async function createAppGrant(challenge: string): Promise<string> {
  let response: Response;
  try {
    response = await fetch(`${window.location.origin}/api/web/app-grants`, {
      method: "POST",
      credentials: "same-origin",
      headers: { "x-tracklet-web": "1", "content-type": "application/json" },
      body: JSON.stringify({ challenge }),
    });
  } catch {
    throw ApiError.from(null);
  }
  const answer: unknown = await response.json().catch(() => null);
  if (!response.ok) throw ApiError.from(answer, response.status);
  return grant.parse(answer).code;
}
