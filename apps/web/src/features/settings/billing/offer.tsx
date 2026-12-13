/**
 * Where the plan is offered outside its settings page: a strip under the page, and a line where
 * AI credits have run out. Nothing shows where nothing is sold.
 */

import { Link } from "@tanstack/react-router";
import { X } from "lucide-react";
import { useState } from "react";
import { IconButton } from "@/components/tracklet/icon-button";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { useBillingStatus } from "./account";
import { BILLING_PREVIEW } from "./preview";
import { monthly } from "./price";

/** How long the invitation stays away once closed. */
const HIDDEN_FOR = 30 * 24 * 60 * 60 * 1000;

const key = (account: string) => `tracklet.planInvitation.${account}`;

function closedLately(account: string) {
  try {
    return Date.now() - Number(localStorage.getItem(key(account)) ?? 0) < HIDDEN_FOR;
  } catch {
    return false;
  }
}

/**
 * A strip that takes its own room at the foot of the panel, so that it covers no button. Never
 * for someone who has the plan or a seat.
 */
export function PlanInvitation() {
  const { slug, session } = useWorkspace();
  const billing = useBillingStatus().data;
  const account = session.account.id;
  const [closed, setClosed] = useState(() => closedLately(account));
  const offered = billing?.enabled && billing.sells && !billing.plan && !billing.seat;
  if (BILLING_PREVIEW || closed || !offered) return null;
  const close = () => {
    setClosed(true);
    try {
      localStorage.setItem(key(account), String(Date.now()));
    } catch {
      // Private windows: closed until the page is left.
    }
  };
  return (
    <aside
      aria-label={t("billing.invite.label")}
      className="paid-card flex shrink-0 items-center gap-3 border-t px-4 py-2.5"
    >
      <p className="min-w-0 flex-1 text-fg-secondary">
        <span className="font-medium text-fg">{t("billing.invite.title")}</span>{" "}
        {t("billing.invite.text", { price: monthly() })}
      </p>
      <Link
        to="/$slug/settings/billing"
        params={{ slug }}
        className="paid-button flex h-7 shrink-0 items-center rounded-md px-3 text-xs font-medium"
      >
        {t("billing.invite.see")}
      </Link>
      <IconButton label={t("billing.invite.hide")} onClick={close}>
        <X size={15} />
      </IconButton>
    </aside>
  );
}

/** Under the agent's box, once no AI credit is left. */
export function NoCreditsLeft() {
  const { slug } = useWorkspace();
  const billing = useBillingStatus().data;
  if (BILLING_PREVIEW || !billing?.enabled || billing.credits_left > 0) return null;
  const paying = billing.plan || billing.seat;
  return (
    <p className="paid-card mt-3 flex flex-wrap items-center justify-center gap-x-2 rounded-lg border px-3 py-2 text-fg-secondary">
      {t("billing.noCredits")}
      {billing.sells && (
        <Link
          to="/$slug/settings/billing"
          params={{ slug }}
          className="font-medium text-link underline underline-offset-2"
        >
          {t(paying ? "billing.buyCredits" : "billing.invite.see")}
        </Link>
      )}
    </p>
  );
}
