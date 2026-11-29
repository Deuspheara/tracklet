/**
 * What a workspace may do, from what is known about its subscription. Pure, and only used by the
 * billing preview: the plans, limits and periods here are examples, not decisions.
 */

export const DAY = 86_400_000;
/** How long everything keeps working after a payment fails. */
export const GRACE_DAYS = 14;
export const TRIAL_DAYS = 14;

export type Plan = "free" | "team";

export interface Limits {
  members: number;
  storageGb: number;
  /** Tokens the agent may use in a day, all runs together. */
  agentDayTokens: number;
}

export const LIMITS: Record<Plan, Limits> = {
  free: { members: 3, storageGb: 1, agentDayTokens: 100_000 },
  team: { members: Number.POSITIVE_INFINITY, storageGb: 100, agentDayTokens: 2_000_000 },
};

export interface Subscription {
  status: "trialing" | "active" | "past_due" | "canceled";
  seats: number;
  /** When the trial or the paid period ends. */
  periodEnd: number;
  /** It runs to the end of the period and stops there. */
  cancels?: boolean;
  /** Since when a payment has been failing. */
  pastDueSince?: number;
}

export interface Facts {
  subscription: Subscription | null;
  members: number;
  storageGb: number;
}

export interface Entitlement {
  plan: Plan;
  state: "active" | "grace" | "read_only";
  limits: Limits;
  /** When this changes by itself, if it will. */
  until: number | null;
}

const entitled = (plan: Plan, state: Entitlement["state"], until: number | null): Entitlement => ({
  plan,
  state,
  limits: LIMITS[plan],
  until,
});

/** Without a paid plan: free, or read-only while the workspace holds more than free allows. */
function unpaid(facts: Facts): Entitlement {
  const free = LIMITS.free;
  const over = facts.members > free.members || facts.storageGb > free.storageGb;
  return entitled("free", over ? "read_only" : "active", null);
}

export function entitlement(facts: Facts, now: number): Entitlement {
  const sub = facts.subscription;
  if (!sub || sub.status === "canceled") return unpaid(facts);
  if (sub.status === "past_due") {
    const ends = (sub.pastDueSince ?? now) + GRACE_DAYS * DAY;
    return now < ends ? entitled("team", "grace", ends) : entitled("team", "read_only", null);
  }
  const over = now >= sub.periodEnd;
  if (over && (sub.status === "trialing" || sub.cancels)) return unpaid(facts);
  const ends = sub.status === "trialing" || sub.cancels ? sub.periodEnd : null;
  return entitled("team", "active", ends);
}
