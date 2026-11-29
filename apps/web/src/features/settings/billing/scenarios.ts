/** The made-up situations the billing preview can show. */
import { DAY, type Facts, GRACE_DAYS, TRIAL_DAYS } from "./entitlement";

/** Example prices per seat and month, in euros. The real ones are not decided. */
export const PRICE = { monthly: 8, yearly: 6.5 };

export type Period = keyof typeof PRICE;

export const SCENARIOS = [
  { id: "free", label: "Free workspace" },
  { id: "trial", label: "Trial" },
  { id: "paid", label: "Paid" },
  { id: "canceling", label: "Canceled, still paid for" },
  { id: "failed", label: "Payment failed" },
  { id: "lapsed", label: "Read-only after grace" },
] as const;

export type ScenarioId = (typeof SCENARIOS)[number]["id"];

export interface Invoice {
  at: number;
  amount: number;
  paid: boolean;
}

export interface Scenario extends Facts {
  agentTokensToday: number;
  invoices: Invoice[];
}

const SEATS = 6;

const bills = (now: number, newestPaid = true): Invoice[] =>
  [0, 1, 2].map((month) => ({
    at: now - (month * 30 + 8) * DAY,
    amount: SEATS * PRICE.monthly,
    paid: month > 0 || newestPaid,
  }));

export function scenario(id: ScenarioId, now: number): Scenario {
  const team = { members: SEATS, storageGb: 4.6, agentTokensToday: 640_000 };
  const seats = SEATS;
  switch (id) {
    case "free":
      return {
        subscription: null,
        members: 2,
        storageGb: 0.3,
        agentTokensToday: 72_000,
        invoices: [],
      };
    case "trial":
      return {
        ...team,
        subscription: { status: "trialing", seats, periodEnd: now + (TRIAL_DAYS - 5) * DAY },
        invoices: [],
      };
    case "paid":
      return {
        ...team,
        subscription: { status: "active", seats, periodEnd: now + 22 * DAY },
        invoices: bills(now),
      };
    case "canceling":
      return {
        ...team,
        subscription: { status: "active", seats, periodEnd: now + 12 * DAY, cancels: true },
        invoices: bills(now),
      };
    case "failed":
      return {
        ...team,
        subscription: {
          status: "past_due",
          seats,
          periodEnd: now + 22 * DAY,
          pastDueSince: now - 4 * DAY,
        },
        invoices: bills(now, false),
      };
    case "lapsed":
      return {
        ...team,
        agentTokensToday: 0,
        subscription: {
          status: "past_due",
          seats,
          periodEnd: now,
          pastDueSince: now - (GRACE_DAYS + 3) * DAY,
        },
        invoices: bills(now, false),
      };
  }
}
