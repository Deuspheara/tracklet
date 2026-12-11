/** The limits of a workspace's agents: how each is said, typed and read. Pure. */

import type { z } from "zod";
import { language, locale, t } from "@/i18n";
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
    title: t("agentSettings.limit.run_cost_cents"),
    hint: t("agentSettings.limit.run_cost_cents.hint"),
    money: true,
  },
  {
    key: "run_minutes",
    group: "run",
    title: t("agentSettings.limit.run_minutes"),
    hint: t("agentSettings.limit.run_minutes.hint"),
  },
  {
    key: "run_turns",
    group: "run",
    title: t("agentSettings.limit.run_turns"),
    hint: t("agentSettings.limit.run_turns.hint"),
  },
  {
    key: "run_tokens",
    group: "run",
    title: t("agentSettings.limit.run_tokens"),
    hint: t("agentSettings.limit.run_tokens.hint"),
  },
  {
    key: "day_tokens",
    group: "run",
    title: t("agentSettings.limit.day_tokens"),
    hint: t("agentSettings.limit.day_tokens.hint"),
  },
  {
    key: "run_rows",
    group: "approval",
    title: t("agentSettings.limit.run_rows"),
    hint: t("agentSettings.limit.run_rows.hint"),
  },
  {
    key: "hour_rows",
    group: "approval",
    title: t("agentSettings.limit.hour_rows"),
    hint: t("agentSettings.limit.hour_rows.hint"),
  },
  {
    key: "batch_rows",
    group: "approval",
    title: t("agentSettings.limit.batch_rows"),
    hint: t("agentSettings.limit.batch_rows.hint"),
  },
];

const numbers = new Intl.NumberFormat(locale());
const decimals = new Intl.NumberFormat(locale(), {
  minimumFractionDigits: 2,
  maximumFractionDigits: 2,
});
const plain = new Intl.NumberFormat(locale(), {
  minimumFractionDigits: 2,
  maximumFractionDigits: 2,
  useGrouping: false,
});

/** `$2.00` */
export const dollars = (cents: number) =>
  t("agentSettings.dollars", { amount: decimals.format(cents / 100) });

/** What a run cost: cents, or "under $0.01". */
export function cost(microUsd: number): string {
  if (microUsd > 0 && microUsd < 10_000)
    return t("agentSettings.costUnder", { amount: dollars(1) });
  return dollars(Math.round(microUsd / 10_000));
}

/** A stored value as it is typed in its field. */
export const typed = (kind: Kind, value: number) =>
  kind.money ? plain.format(value / 100) : numbers.format(value);

/** A stored value as it is read in a sentence. */
export const said = (kind: Kind, value: number) =>
  kind.money ? dollars(value) : numbers.format(value);

/** What was typed, as the value to store; or what is wrong with it. */
export function read(
  kind: Kind,
  limit: Limit,
  text: string,
): { value: number } | { wrong: string } {
  // A comma before one or two last digits of an amount is a decimal one ("2,50"), as is every
  // comma for a French reader; otherwise it only stands between groups of three.
  const bare = text.replace(/[\s$]/g, "");
  const decimal = language === "fr" ? /,/ : /,(?=\d{1,2}$)/;
  const clean = (kind.money ? bare.replace(decimal, ".") : bare).replace(
    language === "fr" ? /$^/ : /,(?=\d{3}(\D|$))/g,
    "",
  );
  const pattern = kind.money ? /^\d+(\.\d{1,2})?$/ : /^\d+$/;
  const value = pattern.test(clean) ? Math.round(Number(clean) * (kind.money ? 100 : 1)) : null;
  if (value === null || value < limit.min || value > limit.max) {
    return {
      wrong: t("agentSettings.limit.outOfRange", {
        title: kind.title,
        min: said(kind, limit.min),
        max: said(kind, limit.max),
      }),
    };
  }
  return { value };
}

/** The line under a limit's name. */
export function explain(kind: Kind, limit: Limit): string {
  const words = { hint: kind.hint, max: said(kind, limit.max) };
  return limit.own === null
    ? t("agentSettings.limit.explainDefault", words)
    : t("agentSettings.limit.explainChanged", { ...words, default: said(kind, limit.default) });
}

/** What bounds a run, in one sentence; empty when the server says nothing of it. */
export function bounds(limits: Limit[]): string {
  const of = (key: string) => limits.find((l) => l.key === key)?.value;
  const [minutes, cents] = [of("run_minutes"), of("run_cost_cents")];
  if (minutes === undefined || cents === undefined) return "";
  // `count` picks the plural; `minutes` is the number as it is shown.
  return t("agentSettings.bounds", {
    count: minutes,
    minutes: numbers.format(minutes),
    cost: dollars(cents),
  });
}
