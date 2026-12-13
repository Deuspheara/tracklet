import { createFileRoute } from "@tanstack/react-router";
import { z } from "zod";
import { AccountBillingPage } from "@/features/settings/billing/account-billing-page";
import { BillingPage } from "@/features/settings/billing/billing-page";
import { BILLING_PREVIEW } from "@/features/settings/billing/preview";

export const Route = createFileRoute("/$slug/settings/billing")({
  validateSearch: z.object({ billing: z.enum(["paid", "portal"]).optional().catch(undefined) }),
  component: Billing,
});

function Billing() {
  const { billing } = Route.useSearch();
  // A build with the preview of plans per seat shows that instead.
  return BILLING_PREVIEW ? <BillingPage /> : <AccountBillingPage from={billing} />;
}
