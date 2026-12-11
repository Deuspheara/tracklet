/** How the billing preview says a plan's state. Pure. */
import { locale } from "@/i18n";
import type { Entitlement, Facts } from "./entitlement";

export const PLAN = { free: "Free", team: "Team" } as const;

// Dates and numbers are written as the app's language writes them; English stays British here.
export const day = (at: number) =>
  new Date(at).toLocaleDateString(locale("en-GB"), {
    day: "numeric",
    month: "long",
    year: "numeric",
  });

export const euros = (amount: number) =>
  amount.toLocaleString(locale("en-GB"), {
    style: "currency",
    currency: "EUR",
    minimumFractionDigits: amount % 1 ? 2 : 0,
  });

export const count = (n: number) => n.toLocaleString(locale("en-GB"));

export interface Notice {
  tone: "info" | "warn" | "danger";
  title: string;
  text: string;
}

/** What is said across the app, when something needs saying. */
export function notice(facts: Facts, now: Entitlement): Notice | null {
  const sub = facts.subscription;
  if (now.state === "read_only") {
    return {
      tone: "danger",
      title: "This workspace is read-only",
      text: "Everything can still be read, searched and exported. Pay, or remove members, to edit again.",
    };
  }
  if (now.state === "grace" && now.until) {
    return {
      tone: "warn",
      title: "The last payment failed",
      text: `Everything keeps working until ${day(now.until)}. Then the workspace becomes read-only.`,
    };
  }
  if (!sub || !now.until) return null;
  return sub.status === "trialing"
    ? {
        tone: "info",
        title: `Trial until ${day(now.until)}`,
        text: "No card is needed to try. Without a plan, the workspace returns to Free.",
      }
    : {
        tone: "info",
        title: `The plan ends on ${day(now.until)}`,
        text: "It was canceled. Nothing is deleted when it ends.",
      };
}

/** The whole of what the desktop and phone apps show: words, no price and no button. */
export function inApps(facts: Facts, now: Entitlement): string {
  if (now.state === "read_only") return "This workspace is read-only.";
  if (now.state === "grace") return `${PLAN[now.plan]} plan. The last payment failed.`;
  const trial = facts.subscription?.status === "trialing" && now.until;
  return trial ? `Trial until ${day(trial)}.` : `${PLAN[now.plan]} plan.`;
}
