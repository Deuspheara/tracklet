import { type Key, t } from "@/i18n";
import { ApiError } from "./api-error";

export { ApiError };

export const errorStatus = (error: unknown) => (error instanceof ApiError ? error.status : null);

/** Refusals people can meet, which the server words in English only. */
const REFUSALS: Record<string, Key> = {
  "invalid or missing token": "refused.signedOut",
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
  "the payment for seats added earlier is not in yet: try again shortly":
    "billing.refused.earlierPayment",
  "every seat is taken": "billing.refused.noFreeSeat",
  "Cannot reach the server": "refused.unreachable",
  "name must be 1..=120 chars": "refused.nameLength",
  "title too long": "refused.titleLong",
  "title must not be empty": "refused.titleEmpty",
  "a recurring issue needs a title": "refused.titleEmpty",
  "a comment must be 1..=20000 chars": "refused.commentLength",
  "a comment must be 1 to 64000 bytes": "refused.commentLong",
  "the text is too long": "refused.textLong",
  "rich text too large": "refused.textLong",
  "the diagram is too long": "refused.diagramLong",
  "a team needs a name": "refused.teamName",
  "a team key is 2 to 6 letters or digits": "refused.teamKey",
  "that key is already used": "refused.teamKeyUsed",
  "invalid name or slug": "refused.workspaceName",
  "slug already taken": "refused.slugTaken",
  "invalid email": "refused.email",
  "invalid email or role": "refused.emailRole",
  "invalid or expired invitation": "refused.invitationGone",
  "invalid or expired code": "refused.codeGone",
  "the file is larger than 5 MB": "refused.fileLarge",
  "empty files cannot be attached": "refused.fileEmpty",
  "a cycle ends after it starts": "refused.cycleDates",
  "it overlaps another cycle of the team": "refused.cycleOverlap",
  "this cycle has already started": "refused.cycleStarted",
  "an issue cannot be its own ancestor": "refused.ownParent",
  "an issue cannot be related to itself": "refused.selfRelated",
  "those issues are already related": "refused.alreadyRelated",
  "admins only": "refused.adminsOnly",
  "no such approval waiting": "refused.alreadyDecided",
  "the edited change touches something else than what was shown": "refused.editElsewhere",
  "this server has no model API key": "refused.noModelKey",
  "this server runs no background work": "refused.noBackground",
  "Something went wrong": "chrome.wentWrong",
  "internal error": "chrome.wentWrong",
};

/** The one refusal with a number in it. */
const BACK_TO_PAID = /^set the number back to (\d+) first, which is free, then add seats$/;

/** A refusal's sentence in the reader's words, or as sent where there are none for it. */
export const refusal = (said: string) => {
  const key = Object.hasOwn(REFUSALS, said) ? REFUSALS[said] : undefined;
  if (key) return t(key);
  const paid = BACK_TO_PAID.exec(said)?.[1];
  return paid ? t("billing.refused.backToPaid", { paid }) : said;
};

export const errorMessage = (error: unknown) =>
  error instanceof Error ? refusal(error.message) : t("chrome.wentWrong");
