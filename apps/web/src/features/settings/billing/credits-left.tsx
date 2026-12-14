/** The AI credits the account may still spend, shown in the agent's box. */

import { useQueryClient } from "@tanstack/react-query";
import { Sparkle } from "lucide-react";
import { useEffect } from "react";
import { billingStatusOptions } from "@/api/generated/@tanstack/react-query.gen";
import { locale, t } from "@/i18n";
import { useBillingStatus } from "./account";
import { BILLING_PREVIEW } from "./preview";

export function CreditsLeft() {
  const billing = useBillingStatus({ fresh: true }).data;
  if (BILLING_PREVIEW || !billing?.enabled) return null;
  const count = Math.max(0, billing.credits_left);
  const shown = count.toLocaleString(locale());
  const said = t("billing.creditsPill", { count, shown });
  return (
    <p className="flex items-center gap-1.5 whitespace-nowrap" title={said}>
      <Sparkle size={16} aria-hidden className="shrink-0 fill-brand text-brand" />
      <span
        aria-hidden
        className="flex h-5 min-w-7 items-center justify-center rounded-full bg-brand px-2 font-semibold text-brand-fg text-xs tabular-nums"
      >
        {shown}
      </span>
      <span className="sr-only">{said}</span>
    </p>
  );
}

/** Asks for the credits again each time the agent stops working: `turn` names that moment. */
export function useCreditsRefresh(turn: string | undefined) {
  const client = useQueryClient();
  useEffect(() => {
    if (turn) void client.invalidateQueries({ queryKey: billingStatusOptions().queryKey });
  }, [turn, client]);
}
