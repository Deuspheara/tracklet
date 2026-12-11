import { createFileRoute } from "@tanstack/react-router";
import { z } from "zod";
import { ConsentPage } from "@/features/oauth/consent-page";
import { requireSession } from "@/features/session/require-session";
import { t } from "@/i18n";
import { useTitle } from "@/lib/use-title";

export const Route = createFileRoute("/oauth/consent")({
  validateSearch: z.object({ request: z.string().catch("") }),
  beforeLoad: ({ context }) => requireSession(context.queryClient),
  component: Consent,
});

function Consent() {
  useTitle(t("chrome.title.authorize"));
  const { request } = Route.useSearch();
  return <ConsentPage request={request} />;
}
