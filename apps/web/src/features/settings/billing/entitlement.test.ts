import { describe, expect, test } from "vitest";
import { DAY, entitlement, type Facts, type Subscription } from "./entitlement";

const NOW = Date.UTC(2026, 10, 29);

const facts = (subscription: Subscription | null, members = 2, storageGb = 0.2): Facts => ({
  subscription,
  members,
  storageGb,
});

const sub = (change: Partial<Subscription>): Subscription => ({
  status: "active",
  seats: 5,
  periodEnd: NOW + 10 * DAY,
  ...change,
});

const outcome = (f: Facts) => {
  const { plan, state } = entitlement(f, NOW);
  return `${plan} ${state}`;
};

describe("entitlement", () => {
  test("a small workspace without a subscription is free", () => {
    expect(outcome(facts(null))).toBe("free active");
  });

  test("a paid plan and a running trial give everything", () => {
    expect(outcome(facts(sub({}), 5))).toBe("team active");
    expect(outcome(facts(sub({ status: "trialing" }), 5))).toBe("team active");
  });

  test("a failed payment keeps full access for the grace period, then reads only", () => {
    const failing = (days: number) =>
      facts(sub({ status: "past_due", pastDueSince: NOW - days * DAY }), 5);
    expect(outcome(failing(13))).toBe("team grace");
    expect(outcome(failing(14))).toBe("team read_only");
  });

  test("a cancellation waits for the end of the paid period", () => {
    expect(entitlement(facts(sub({ cancels: true }), 5), NOW).until).toBe(NOW + 10 * DAY);
    expect(outcome(facts(sub({ cancels: true, periodEnd: NOW - DAY }), 2))).toBe("free active");
  });

  test("without a plan, holding more than free allows is read-only", () => {
    expect(outcome(facts(sub({ status: "canceled" }), 4))).toBe("free read_only");
    expect(outcome(facts(sub({ status: "trialing", periodEnd: NOW }), 2, 3))).toBe(
      "free read_only",
    );
  });
});
