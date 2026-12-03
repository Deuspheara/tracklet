/** What a connection is doing, in words: GitHub's, or any connector's. */
import type { z } from "zod";
import { ago, until } from "@/lib/dates";
import type { githubApp } from "../admin-api";

export type Connection = z.infer<typeof githubApp>["connections"][number];

export type Tone = "good" | "quiet" | "bad";

export function standing(c: Connection): { label: string; tone: Tone } {
  if (c.revoked) return { label: "Access removed", tone: "bad" };
  if (c.problem) return { label: "Sync failing", tone: "bad" };
  if (c.health === "failing") return { label: "Deliveries missed", tone: "bad" };
  if (c.health === "healthy") return { label: "Receiving deliveries", tone: "good" };
  return { label: "No deliveries lately", tone: "quiet" };
}

/** How a connector names what it reads. */
export type Words = { one: string; many: string };

const REPOSITORIES: Words = { one: "repository", many: "repositories" };

/** The line under a connection: what it reads and when. */
export function summary(c: Connection, now = Date.now(), words: Words = REPOSITORIES): string {
  if (c.revoked) return "Connect again to give Tracklet access.";
  if (c.synced_at === null) return "Not read yet.";
  const count = c.repositories.length;
  const parts = [
    `${count} ${count === 1 ? words.one : words.many}`,
    `read ${ago(c.synced_at, now)}`,
  ];
  if (c.changed_at !== null) parts.push(`last change ${ago(c.changed_at, now)}`);
  if (c.next_sync_at !== null) parts.push(`next ${until(c.next_sync_at, now)}`);
  return parts.join(" · ");
}
