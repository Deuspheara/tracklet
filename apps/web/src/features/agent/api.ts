/** Chats with the agent: what the server shows of them, and what can be asked of it. */
import { queryOptions } from "@tanstack/react-query";
import { z } from "zod";
import { core } from "@/api/core";
import { agentRun, approval, done, limit, useAdminAction } from "@/features/settings/admin-api";
import { recap } from "./recap";

const block = z.discriminatedUnion("type", [
  z.object({ type: z.literal("thinking"), text: z.string() }),
  z.object({ type: z.literal("text"), text: z.string() }),
  /** A tool being asked for, before the reply that asks is whole. */
  z.object({ type: z.literal("calling"), name: z.string() }),
  z.object({
    type: z.literal("tool"),
    name: z.string(),
    input: z.unknown(),
    status: z.string(),
    call: z.string().optional(),
    summary: z.string().nullish(),
    effect: z.string().nullish(),
    problem: z.string().nullish(),
    result: z.unknown().optional(),
    can_undo: z.boolean().optional(),
    approval: approval.nullish(),
  }),
]);

const turn = z.object({
  id: z.string(),
  prompt: z.string(),
  status: agentRun.shape.status,
  problem: z.string().nullable(),
  stopped_by: z.string().nullable(),
  created_at: z.number(),
  /** Absent from an older server: no cost is shown. */
  cost_credits: z.number().optional(),
  blocks: z.array(block),
  live: z.array(block),
  /** What the session came to; absent from an older server. */
  recap: recap.nullish(),
});

const chat = z.object({ id: z.string(), turns: z.array(turn), batch: z.number() });

const chats = z.object({
  chats: z.array(
    z.object({ id: z.string(), title: z.string(), status: z.string(), used_at: z.number() }),
  ),
  /** Why nothing can be asked here, if nothing can. */
  unavailable: z.string().nullable(),
  limits: z.array(limit),
});

export type Block = z.infer<typeof block>;
export type ToolBlock = Extract<Block, { type: "tool" }>;
export type Turn = z.infer<typeof turn>;
export type ChatSummary = z.infer<typeof chats>["chats"][number];

const GOING = ["queued", "running", "waiting"];
export const isGoing = (status: string | undefined) => GOING.includes(status ?? "");

/** How often a chat is read again while the agent writes. */
const WATCH_MS = 600;

export const agentQueries = {
  chats: (ws: string) =>
    queryOptions({
      queryKey: ["admin", ws, "agents", "chats"],
      queryFn: () => core("GET", `/workspaces/${ws}/ai/chats`, chats),
      refetchInterval: (query) =>
        query.state.data?.chats.some((c) => isGoing(c.status)) ? 3_000 : 30_000,
    }),
  chat: (ws: string, id: string) =>
    queryOptions({
      queryKey: ["admin", ws, "agents", "chat", id],
      queryFn: () => core("GET", `/workspaces/${ws}/ai/chats/${id}`, chat),
      refetchInterval: (query) => {
        const status = query.state.data?.turns.at(-1)?.status;
        if (!status) return WATCH_MS;
        if (status === "waiting") return 2_000;
        return isGoing(status) ? WATCH_MS : false;
      },
    }),
};

const started = z.object({ id: z.string(), chat: z.string() });

export const useSend = (ws: string) =>
  useAdminAction(ws, (body: { prompt: string; chat?: string }) =>
    core("POST", `/workspaces/${ws}/ai/runs`, started, body),
  );

export const useStop = (ws: string) =>
  useAdminAction(ws, (run: string) => done("POST", `/workspaces/${ws}/ai/runs/${run}/cancel`));

export const useUndo = (ws: string) =>
  useAdminAction(ws, (call: string) => done("POST", `/workspaces/${ws}/ai/calls/${call}/undo`));
