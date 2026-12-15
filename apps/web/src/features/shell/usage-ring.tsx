/**
 * The month's AI credits as a ring at the foot of the rail: what is left, at a glance, on every
 * screen. Orange from 80% spent, red when none is left. It asks nothing new: the shell already
 * keeps the billing status. A server that limits nothing shows no ring.
 */

import { Link } from "@tanstack/react-router";
import { useBillingStatus } from "@/features/settings/billing/account";
import { useWorkspace } from "@/features/workspace/context";
import { locale, t } from "@/i18n";
import { SPOT, Tip } from "./rail-tip";

const R = 11;
const LENGTH = 2 * Math.PI * R;

export function UsageRing() {
  const { slug } = useWorkspace();
  const billing = useBillingStatus().data;
  if (!billing?.enabled || billing.monthly_credits <= 0) return null;
  const left = Math.max(0, billing.credits_left);
  const spent = Math.min(1, 1 - left / billing.monthly_credits);
  const tone = spent >= 1 ? "text-danger" : spent >= 0.8 ? "text-warn" : "text-brand";
  const label = t("rail.credits", {
    left: left.toLocaleString(locale()),
    total: billing.monthly_credits.toLocaleString(locale()),
  });
  return (
    <Tip label={label}>
      <Link to="/$slug/settings/billing" params={{ slug }} aria-label={label} className={SPOT}>
        <svg width="28" height="28" viewBox="0 0 28 28" aria-hidden className={tone}>
          <circle cx="14" cy="14" r={R} fill="none" strokeWidth="3" className="stroke-control" />
          <circle
            cx="14"
            cy="14"
            r={R}
            fill="none"
            strokeWidth="3"
            strokeLinecap="round"
            stroke="currentColor"
            strokeDasharray={LENGTH}
            strokeDashoffset={LENGTH * (1 - spent)}
            transform="rotate(-90 14 14)"
          />
        </svg>
      </Link>
    </Tip>
  );
}
