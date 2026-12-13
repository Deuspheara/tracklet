import { createFileRoute } from "@tanstack/react-router";
import { useCallback } from "react";
import { z } from "zod";
import { AccountBillingPage } from "@/features/settings/billing/account-billing-page";
import { BillingPage } from "@/features/settings/billing/billing-page";
import { BILLING_PREVIEW } from "@/features/settings/billing/preview";

export const Route = createFileRoute("/$slug/settings/billing")({
  validateSearch: z.object({
    billing: z.enum(["paid", "added", "portal"]).optional().catch(undefined),
  }),
  component: Billing,
});

function Billing() {
  const { billing } = Route.useSearch();
  const navigate = Route.useNavigate();
  const drop = useCallback(() => void navigate({ search: {}, replace: true }), [navigate]);
  // A build with the preview of plans per seat shows that instead.
  return BILLING_PREVIEW ? <BillingPage /> : <AccountBillingPage from={billing} onWaited={drop} />;
}
