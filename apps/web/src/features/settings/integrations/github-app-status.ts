/** What a connection is doing, in words: GitHub's, or any connector's. */

import type { z } from "zod";
import { t } from "@/i18n";
import { ago, until } from "@/lib/dates";
import type { githubApp } from "../admin-api";

export type Connection = z.infer<typeof githubApp>["connections"][number];

export type Tone = "good" | "quiet" | "bad";

export function standing(c: Connection): { label: string; tone: Tone } {
  if (c.revoked) return { label: t("integrations.status.removed"), tone: "bad" };
  if (c.problem) return { label: t("integrations.status.failing"), tone: "bad" };
  if (c.health === "failing") return { label: t("integrations.status.missed"), tone: "bad" };
  if (c.health === "healthy") return { label: t("integrations.status.receiving"), tone: "good" };
  return { label: t("integrations.status.quiet"), tone: "quiet" };
}

/** How a connector names what it reads. */
export type Words = { one: string; many: string };

const REPOSITORIES: Words = { one: "repository", many: "repositories" };

/** The nouns the connectors send; one this list lacks is shown as the server says it. */
const NOUNS = ["repository", "project", "channel", "resource"] as const;
const noun = (words: Words) => NOUNS.find((n) => n === words.one);

export function resourceOne(words: Words): string {
  const known = noun(words);
  return known ? t(`integrations.noun.${known}.one`) : words.one;
}

export function resourceMany(words: Words): string {
  const known = noun(words);
  return known ? t(`integrations.noun.${known}.many`) : words.many;
}

function resourceCount(count: number, words: Words): string {
  const known = noun(words);
  if (known) return t(`integrations.count.${known}`, { count });
  return `${count} ${count === 1 ? words.one : words.many}`;
}

/** The line under a connection: what it reads and when. */
export function summary(c: Connection, now = Date.now(), words: Words = REPOSITORIES): string {
  if (c.revoked) return t("integrations.summary.revoked");
  if (c.synced_at === null) return t("integrations.summary.unread");
  const parts = [
    resourceCount(c.repositories.length, words),
    t("integrations.summary.read", { time: ago(c.synced_at, now) }),
  ];
  if (c.changed_at !== null) {
    parts.push(t("integrations.summary.changed", { time: ago(c.changed_at, now) }));
  }
  if (c.next_sync_at !== null) {
    parts.push(t("integrations.summary.next", { time: until(c.next_sync_at, now) }));
  }
  return parts.join(" · ");
}
