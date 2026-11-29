/** How what agents ask and do is said. */
import type { z } from "zod";
import { until } from "@/lib/dates";
import type { agentRunDetail, agents } from "../admin-api";
import { cost, dollars } from "./limits";

type RunDetail = z.infer<typeof agentRunDetail>;
type Agents = z.infer<typeof agents>;
export type Approval = Agents["approvals"][number];
export type Call = Agents["calls"][number];
export type Run = Agents["runs"][number];

const WHY: Record<string, string> = {
  external: "It leaves Tracklet",
  destructive: "It removes or closes things",
  every_write: "Every change needs approval here",
  limit: "It passes a write limit",
  changed: "What it touches changed since it was asked",
};

/** Why a person is asked, and until when. */
export function reason(approval: Approval, now = Date.now()): string {
  const why = WHY[approval.why] ?? "It needs approval";
  return `${why} · expires ${until(approval.expires_at, now)}`;
}

/** Rows a batch offers to cover, where the workspace lets it cover that many. */
export const batchOffer = (most: number) => Math.max(0, Math.min(10, most));

/** Whether a batch of the same tool in the same run may be offered. */
export const canBatch = (approval: Approval) =>
  approval.run_id !== null && approval.effect === "write";

const STATUS: Record<string, string> = {
  proposed: "Being checked",
  waiting: "Waiting for approval",
  allowed: "Being done",
  done: "Done",
  refused: "Refused",
  rejected: "Rejected",
  expired: "Expired",
  failed: "Failed",
  undone: "Undone",
  queued: "Queued",
  running: "Running",
  cancelled: "Cancelled",
};

export const statusWord = (status: string) => STATUS[status] ?? status;

/** What a tool does, for a call that never came to describe itself (it failed before). */
const TOOL: Record<string, string> = {
  get_issue: "Read an issue",
  get_pull_request: "Read a pull request",
  link_pr_to_issue: "Link a pull request to an issue",
};

export const callTitle = (call: Pick<Call, "summary" | "tool">) =>
  call.summary ?? TOOL[call.tool] ?? call.tool;

/** The server's reasons start in lower case, to be read after other words. Alone, they do not. */
export const sentence = (text: string) => text.charAt(0).toUpperCase() + text.slice(1);

/** A run that may still do something. */
export const going = (run: Pick<Run, "status">) =>
  ["queued", "running", "waiting"].includes(run.status);

const STOPPED: Record<string, string> = {
  run_turns: "Stopped at the turn limit",
  run_tokens: "Stopped at the token limit",
  run_cost_cents: "Stopped at the money limit",
  run_minutes: "Stopped at the time limit",
  day_tokens: "Stopped at the day's token limit",
};

/** Where a run stands: a run a limit ended says so rather than "Failed". */
export const runWord = (run: Pick<Run, "status" | "stopped_by">) =>
  (run.stopped_by && STOPPED[run.stopped_by]) || statusWord(run.status);

/** What a run has used, in one line; of its limits while it can still reach them. */
export function usage(run: RunDetail): string {
  const of = (used: string, limit: string) => (going(run) ? `${used} of ${limit}` : used);
  const count = (n: number) => n.toLocaleString("en-US");
  const minutes = Math.floor(run.working_ms / 60_000);
  const seconds = Math.floor(run.working_ms / 1000) % 60;
  const worked = minutes ? `${minutes} min ${seconds}s` : `${seconds}s`;
  return [
    run.model,
    `${of(count(run.turns), count(run.limits.run_turns))} turns`,
    `${of(count(run.tokens), count(run.limits.run_tokens))} tokens`,
    of(cost(run.cost_micro_usd), dollars(run.limits.run_cost_cents)),
    `${of(worked, `${run.limits.run_minutes} min`)} worked`,
  ].join(" · ");
}
