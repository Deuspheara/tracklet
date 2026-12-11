import { createFileRoute } from "@tanstack/react-router";
import { AccountBillingPage } from "@/features/settings/billing/account-billing-page";
import { BillingPage } from "@/features/settings/billing/billing-page";
import { BILLING_PREVIEW } from "@/features/settings/billing/preview";

export const Route = createFileRoute("/$slug/settings/billing")({
  // A build with the preview of plans per seat shows that instead.
  component: () => (BILLING_PREVIEW ? <BillingPage /> : <AccountBillingPage />),
});
