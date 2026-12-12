import { type Key, t } from "@/i18n";
import { ApiError } from "./api-error";

export { ApiError };

export const errorStatus = (error: unknown) => (error instanceof ApiError ? error.status : null);

/** Refusals people can meet, which the server words in English only. */
const REFUSALS: Record<string, Key> = {
  "permission denied: only the person who created this, or an admin, can delete it":
    "refused.deleteNotYours",
  "permission denied: this is used by a team you are not in; ask someone in that team, or join it first":
    "refused.otherTeam",
  "permission denied: cannot write into a group you do not belong to": "refused.otherTeamWrite",
  "you can only add an agent to teams you are in": "refused.agentTeams",
};

export const errorMessage = (error: unknown) => {
  if (!(error instanceof Error)) return "Something went wrong";
  const key = Object.hasOwn(REFUSALS, error.message) ? REFUSALS[error.message] : undefined;
  return key ? t(key) : error.message;
};
