/** The limits of a workspace's agents: how each is said, typed and read. Pure. */
import type { z } from "zod";
import type { limit } from "../admin-api";

export type Limit = z.infer<typeof limit>;

/** Where a limit is listed. */
export type Group = "run" | "approval";

interface Kind {
  key: string;
  group: Group;
  title: string;
  /** What it bounds, in a sentence. */
  hint: string;
  /** Typed in dollars, kept in cents. */
  money?: boolean;
}

/** In the order they are listed. A limit the server has and this list lacks is not shown. */
export const LIMITS: Kind[] = [
  {
    key: "run_cost_cents",
    group: "run",
    title: "Money for a run",
    hint: "US dollars of model calls, at list prices.",
    money: true,
  },
  {
    key: "run_minutes",
    group: "run",
    title: "Minutes a run works",
    hint: "Waiting for your approval does not count.",
  },
  { key: "run_turns", group: "run", title: "Turns in a run", hint: "Times the model is asked." },
  { key: "run_tokens", group: "run", title: "Tokens in a run", hint: "Read and written." },
  {
    key: "day_tokens",
    group: "run",
    title: "Tokens in a day",
    hint: "All runs of the workspace together.",
  },
  {
    key: "run_rows",
    group: "approval",
    title: "Changes in a run",
    hint: "Rows an agent changes in one run, or with one key in an hour, before it asks.",
  },
  {
    key: "hour_rows",
    group: "approval",
    title: "Changes in an hour",
    hint: "Rows changed for one person in an hour before an agent asks.",
  },
  {
    key: "batch_rows",
    group: "approval",
    title: "Changes a batch covers",
    hint: "The most one approval of “and more like it” allows.",
  },
];

const numbers = new Intl.NumberFormat("en-US");

/** `$2.00` */
export const dollars = (cents: number) =>
  `$${(cents / 100).toLocaleString("en-US", { minimumFractionDigits: 2, maximumFractionDigits: 2 })}`;

/** What a run cost: cents, or "under $0.01". */
export function cost(microUsd: number): string {
  if (microUsd > 0 && microUsd < 10_000) return "under $0.01";
  return dollars(Math.round(microUsd / 10_000));
}

/** A stored value as it is typed in its field. */
export const typed = (kind: Kind, value: number) =>
  kind.money ? (value / 100).toFixed(2) : numbers.format(value);

/** A stored value as it is read in a sentence. */
export const said = (kind: Kind, value: number) =>
  kind.money ? dollars(value) : numbers.format(value);

/** What was typed, as the value to store; or what is wrong with it. */
export function read(
  kind: Kind,
  limit: Limit,
  text: string,
): { value: number } | { wrong: string } {
  const clean = text.trim().replace(/^\$/, "").replaceAll(",", "").replaceAll(" ", "");
  const pattern = kind.money ? /^\d+(\.\d{1,2})?$/ : /^\d+$/;
  const value = pattern.test(clean) ? Math.round(Number(clean) * (kind.money ? 100 : 1)) : null;
  if (value === null || value < limit.min || value > limit.max) {
    return {
      wrong: `${kind.title}: from ${said(kind, limit.min)} to ${said(kind, limit.max)} on this server.`,
    };
  }
  return { value };
}

/** The line under a limit's name. */
export function explain(kind: Kind, limit: Limit): string {
  const standing =
    limit.own === null ? "Default" : `Default ${said(kind, limit.default)}, changed here`;
  return `${kind.hint} ${standing}; at most ${said(kind, limit.max)} on this server.`;
}

/** What bounds a run, in one sentence; empty when the server says nothing of it. */
export function bounds(limits: Limit[]): string {
  const of = (key: string) => limits.find((l) => l.key === key)?.value;
  const [minutes, cents] = [of("run_minutes"), of("run_cost_cents")];
  if (minutes === undefined || cents === undefined) return "";
  const time = `${numbers.format(minutes)} ${minutes === 1 ? "minute" : "minutes"}`;
  return `A run stops after ${time} of work or ${dollars(cents)}.`;
}
