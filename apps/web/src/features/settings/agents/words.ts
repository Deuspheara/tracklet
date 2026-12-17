/** How what agents ask and do is said. */

import type { z } from "zod";
import { locale, t } from "@/i18n";
import { until } from "@/lib/dates";
import type { agentRunDetail, agents } from "../admin-api";
import { credits } from "./limits";

type RunDetail = z.infer<typeof agentRunDetail>;
type Agents = z.infer<typeof agents>;
export type Approval = Agents["approvals"][number];
export type Call = Agents["calls"][number];
export type Run = Agents["runs"][number];

const WHY: Record<string, string> = {
  external: t("agentSettings.why.external"),
  destructive: t("agentSettings.why.destructive"),
  every_write: t("agentSettings.why.every_write"),
  limit: t("agentSettings.why.limit"),
  outside_text: t("agentSettings.why.outside_text"),
  odd_text: t("agentSettings.why.odd_text"),
  changed: t("agentSettings.why.changed"),
};

/** Why a person is asked, and until when. */
export function reason(approval: Approval, now = Date.now()): string {
  const why = WHY[approval.why] ?? t("agentSettings.why.other");
  return `${why} · ${t("agentSettings.expires", { time: until(approval.expires_at, now) })}`;
}

/** Rows a batch offers to cover, where the workspace lets it cover that many. */
export const batchOffer = (most: number) => Math.max(0, Math.min(10, most));

/** Whether a batch of the same tool in the same run may be offered. */
export const canBatch = (approval: Approval) =>
  approval.run_id !== null &&
  approval.effect === "write" &&
  !["outside_text", "odd_text"].includes(approval.why);

const STATUS: Record<string, string> = {
  proposed: t("agentSettings.status.proposed"),
  waiting: t("agentSettings.status.waiting"),
  allowed: t("agentSettings.status.allowed"),
  done: t("agentSettings.status.done"),
  refused: t("agentSettings.status.refused"),
  rejected: t("agentSettings.status.rejected"),
  expired: t("agentSettings.status.expired"),
  failed: t("agentSettings.status.failed"),
  undone: t("agentSettings.status.undone"),
  queued: t("agentSettings.status.queued"),
  running: t("agentSettings.status.running"),
  cancelled: t("agentSettings.status.cancelled"),
};

export const statusWord = (status: string) => STATUS[status] ?? status;

/** What a tool does, for a call that never came to describe itself (it failed before). */
const TOOL: Record<string, string> = {
  get_issue: t("agentSettings.tool.get_issue"),
  get_pull_request: t("agentSettings.tool.get_pull_request"),
  link_pr_to_issue: t("agentSettings.tool.link_pr_to_issue"),
};

export const callTitle = (call: Pick<Call, "summary" | "tool">) =>
  call.summary ?? TOOL[call.tool] ?? call.tool;

/** The server's reasons start in lower case, to be read after other words. Alone, they do not. */
export const sentence = (text: string) => text.charAt(0).toUpperCase() + text.slice(1);

/** A run that may still do something. */
export const going = (run: Pick<Run, "status">) =>
  ["queued", "running", "waiting"].includes(run.status);

const STOPPED: Record<string, string> = {
  run_turns: t("agentSettings.stopped.run_turns"),
  run_tokens: t("agentSettings.stopped.run_tokens"),
  run_cost_cents: t("agentSettings.stopped.run_cost_cents"),
  run_minutes: t("agentSettings.stopped.run_minutes"),
  day_tokens: t("agentSettings.stopped.day_tokens"),
};

/** Where a run stands: a run a limit ended says so rather than "Failed". */
export const runWord = (run: Pick<Run, "status" | "stopped_by">) =>
  (run.stopped_by && STOPPED[run.stopped_by]) || statusWord(run.status);

/** The credits a run has spent; nothing from a server that does not say. */
function spent({ cost_credits, limits }: RunDetail, live: boolean): string[] {
  if (cost_credits === undefined) return [];
  if (!live) return [credits(cost_credits)];
  const used = cost_credits.toLocaleString(locale());
  const limit = credits(limits.run_cost_credits ?? limits.run_cost_cents);
  return [t("agentSettings.usage.of", { used, limit })];
}

/** What a run has used, in one line; of its limits while it can still reach them. */
export function usage(run: RunDetail): string {
  const live = going(run);
  const count = (n: number) => n.toLocaleString(locale());
  const minutes = Math.floor(run.working_ms / 60_000);
  const seconds = Math.floor(run.working_ms / 1000) % 60;
  const worked = minutes
    ? t("agentSettings.usage.minutesSeconds", { minutes, seconds })
    : t("agentSettings.usage.seconds", { seconds });
  // `count` picks the plural: of the limit where one is said.
  const turns = {
    count: live ? run.limits.run_turns : run.turns,
    used: count(run.turns),
    limit: count(run.limits.run_turns),
  };
  const tokens = {
    count: live ? run.limits.run_tokens : run.tokens,
    used: count(run.tokens),
    limit: count(run.limits.run_tokens),
  };
  const time = {
    used: worked,
    limit: t("agentSettings.usage.minutes", { minutes: run.limits.run_minutes }),
  };
  return [
    run.model,
    live ? t("agentSettings.usage.turnsOf", turns) : t("agentSettings.usage.turns", turns),
    live ? t("agentSettings.usage.tokensOf", tokens) : t("agentSettings.usage.tokens", tokens),
    ...spent(run, live),
    live ? t("agentSettings.usage.workedOf", time) : t("agentSettings.usage.worked", time),
  ].join(" · ");
}
