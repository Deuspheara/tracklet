import { describe, expect, it } from "vitest";
import { bounds, credits, explain, LIMITS, type Limit, read, typed } from "./limits";

const kind = (key: string) => {
  const found = LIMITS.find((k) => k.key === key);
  if (!found) throw new Error(key);
  return found;
};
const spend: Limit = {
  key: "run_cost_cents",
  value: 200,
  own: null,
  default: 200,
  min: 1,
  max: 100_000,
};

describe("read", () => {
  it("takes whole numbers, credits included", () => {
    const credit = (text: string) => read(kind("run_cost_cents"), spend, text);
    expect(credit("1,000")).toEqual({ value: 1_000 });
    expect(credit("150")).toEqual({ value: 150 });
    for (const wrong of ["0", "100001", "1.5", "2,50", "$2", "-1", "two", "1e2", ""]) {
      expect(credit(wrong)).toHaveProperty("wrong");
    }
    const tokens = { ...spend, key: "run_tokens", max: 400_000 };
    expect(read(kind("run_tokens"), tokens, "400,000")).toEqual({ value: 400_000 });
    expect(read(kind("run_tokens"), tokens, "1.5")).toHaveProperty("wrong");
  });
});

describe("wording", () => {
  it("shows stored values as they are typed and said", () => {
    expect(typed(400_000)).toBe("400,000");
    expect(explain(kind("run_cost_cents"), spend)).toMatch(
      /Default; at most 100,000 credits on this server\.$/,
    );
    expect(explain(kind("run_cost_cents"), { ...spend, own: 50 })).toMatch(
      /Default 200 credits, changed here/,
    );
    expect(credits(1)).toBe("1 credit");
  });
  it("says what stops a run", () => {
    expect(bounds([spend, { ...spend, key: "run_minutes", value: 1 }])).toBe(
      "A run stops after 1 minute of work or 200 credits.",
    );
    expect(bounds([])).toBe("");
  });
});
