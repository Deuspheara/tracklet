import { describe, expect, it } from "vitest";
import type { InboxItem } from "@/api/generated";
import { defaultRule, needsAttention, shownIn } from "./priority";

const item = (more: Partial<InboxItem>): InboxItem => ({
  id: "1",
  kind: 3,
  title: "t",
  actor_id: "a",
  created_at: 0,
  read: false,
  from_agent: false,
  ...more,
});

describe("the priority rule", () => {
  it("goes by kind, source and urgency", () => {
    const rule = defaultRule();
    expect(needsAttention(item({ kind: 1 }), rule)).toBe(true);
    expect(needsAttention(item({}), rule)).toBe(false);
    expect(needsAttention(item({ priority: 1 }), rule)).toBe(true);
    const quiet = { ...rule, agents: false, urgent: false };
    expect(needsAttention(item({ kind: 1, from_agent: true }), quiet)).toBe(false);
    expect(needsAttention(item({ kind: 4, from_agent: true }), quiet)).toBe(true);
  });

  it("splits the inbox into its tabs", () => {
    const items = [item({ id: "m", kind: 1 }), item({ id: "c", read: true })];
    const ids = (tab: "all" | "priority" | "other", unreadOnly = false) =>
      shownIn(items, { tab, unreadOnly }, defaultRule()).map((i) => i.id);
    expect([ids("all"), ids("priority"), ids("other")]).toEqual([["m", "c"], ["m"], ["c"]]);
    expect(ids("all", true)).toEqual(["m"]);
  });
});
