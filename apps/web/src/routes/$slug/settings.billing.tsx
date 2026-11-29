import { createFileRoute, notFound } from "@tanstack/react-router";
import { BillingPage } from "@/features/settings/billing/billing-page";
import { BILLING_PREVIEW } from "@/features/settings/billing/preview";

export const Route = createFileRoute("/$slug/settings/billing")({
  beforeLoad: () => {
    if (!BILLING_PREVIEW) throw notFound();
  },
  component: () => (BILLING_PREVIEW ? <BillingPage /> : null),
});
