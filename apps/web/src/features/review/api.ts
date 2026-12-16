/** The one queue of what waits for a person: agent approvals and triage. */
import { queryOptions } from "@tanstack/react-query";
import { z } from "zod";
import { web } from "@/api/core";
import type { Waiting } from "@/api/generated";
import { approval } from "@/features/settings/admin-api";

const item = z.discriminatedUnion("kind", [
  z.object({ kind: z.literal("approval"), team_id: z.string().nullable(), approval }),
  z.object({
    kind: z.literal("triage"),
    team_id: z.string(),
    waiting: z.custom<Waiting>(),
  }),
]);

const review = z.object({ items: z.array(item), snoozed: z.number() });

export function reviewOptions(ws: string, team: string | undefined, snoozed: boolean) {
  const params = new URLSearchParams({ snoozed: String(snoozed) });
  if (team) params.set("team", team);
  return queryOptions({
    queryKey: [{ _id: "getReview", path: { ws }, query: { team, snoozed } }],
    queryFn: () => web("GET", `/workspaces/${ws}/review?${params}`, review),
  });
}
