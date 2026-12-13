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
  "you have the plan already": "billing.error.havePlan",
  "a payment page is being opened: try again shortly": "billing.refused.pageOpening",
  "you have a subscription already: change it on the billing portal":
    "billing.refused.haveSubscription",
  "another change is being made: try again shortly": "billing.refused.otherChange",
  "this workspace has a team plan already": "billing.refused.haveTeam",
  "this workspace has no team plan": "billing.refused.noTeam",
  "take seats back before lowering their number": "billing.refused.takeSeatsBack",
  "the plan is renewing: try again once its payment is in": "billing.refused.renewing",
  "the payment for more seats was declined": "billing.refused.declined",
  "the payment for more seats did not go through": "billing.refused.notThrough",
  "every seat is taken": "billing.refused.noFreeSeat",
};

export const errorMessage = (error: unknown) => {
  if (!(error instanceof Error)) return "Something went wrong";
  const key = Object.hasOwn(REFUSALS, error.message) ? REFUSALS[error.message] : undefined;
  return key ? t(key) : error.message;
};
