import { describe, expect, it } from "vitest";
import {
  type Approval,
  batchOffer,
  callTitle,
  canBatch,
  reason,
  runWord,
  sentence,
  statusWord,
  usage,
} from "./words";

const approval: Approval = {
  id: "a",
  why: "external",
  tool: "link_pr_to_issue",
  run_id: "r",
  summary: "s",
  effect: "write",
  rows: 1,
  requested_for: "u",
  requested_name: "Ada",
  created_at: 0,
  expires_at: 3 * 86_400_000,
  hidden: false,
};

describe("reason", () => {
  it("says why and until when", () => {
    expect(reason(approval, 0)).toBe("It leaves Tracklet · expires in 3d");
    expect(reason({ ...approval, why: "new" }, 0)).toMatch(/^It needs approval/);
  });
});

describe("canBatch", () => {
  it("offers a batch for a run's own changes only", () => {
    expect(canBatch(approval)).toBe(true);
    expect(canBatch({ ...approval, run_id: null })).toBe(false);
    expect(canBatch({ ...approval, effect: "external" })).toBe(false);
    expect(canBatch({ ...approval, effect: "destructive" })).toBe(false);
  });
});

describe("statusWord", () => {
  it("names every state and passes the unknown through", () => {
    expect(statusWord("waiting")).toBe("Waiting for approval");
    expect(statusWord("other")).toBe("other");
  });
});

describe("batchOffer", () => {
  it("is ten, or what the workspace allows", () => {
    expect([50, 10, 3, 0].map(batchOffer)).toEqual([10, 10, 3, 0]);
  });
});

describe("runWord", () => {
  it("says which limit ended a run", () => {
    expect(runWord({ status: "failed", stopped_by: "run_cost_cents" })).toBe(
      "Stopped at the money limit",
    );
    expect(runWord({ status: "failed", stopped_by: null })).toBe("Failed");
  });
});

describe("usage", () => {
  const run = {
    id: "r",
    status: "waiting" as const,
    model: "claude-opus-5-5",
    turns: 2,
    tokens: 12_000,
    cost_micro_usd: 48_000,
    working_ms: 65_000,
    limits: { run_turns: 20, run_tokens: 400_000, run_cost_cents: 200, run_minutes: 15 },
    said: [],
  };
  it("measures a run that goes against its limits", () => {
    expect(usage(run)).toBe(
      "claude-opus-5-5 · 2 of 20 turns · 12,000 of 400,000 tokens · $0.05 of $2.00 · 1 min 5s of 15 min worked",
    );
  });
  it("only counts what an ended run used: the limits may have changed since", () => {
    expect(usage({ ...run, status: "done", working_ms: 4_000 })).toBe(
      "claude-opus-5-5 · 2 turns · 12,000 tokens · $0.05 · 4s worked",
    );
  });
});

describe("a call that failed before it described itself", () => {
  it("is named by what its tool does, and its reason reads as a sentence", () => {
    expect(callTitle({ summary: null, tool: "link_pr_to_issue" })).toBe(
      "Link a pull request to an issue",
    );
    expect(callTitle({ summary: null, tool: "a_newer_tool" })).toBe("a_newer_tool");
    expect(sentence("there is no pull request")).toBe("There is no pull request");
  });
});
