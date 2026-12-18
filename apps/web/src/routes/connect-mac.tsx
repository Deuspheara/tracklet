import { createFileRoute } from "@tanstack/react-router";
import { z } from "zod";
import { BrokenConnectMac, ConnectMacPage } from "@/features/connect-mac/connect-mac-page";
import { CHALLENGE } from "@/features/connect-mac/grant";
import { requireSession } from "@/features/session/require-session";
import { t } from "@/i18n";
import { useTitle } from "@/lib/use-title";

const usable = z.string().regex(CHALLENGE);

export const Route = createFileRoute("/connect-mac")({
  // The router reads a query value as JSON first: keep only what stayed the written text.
  validateSearch: z.object({ challenge: usable.optional().catch(undefined) }),
  beforeLoad: ({ context, search }) =>
    search.challenge ? requireSession(context.queryClient) : undefined,
  component: ConnectMac,
});

function ConnectMac() {
  useTitle(t("connectMac.title"));
  const { challenge } = Route.useSearch();
  return challenge ? <ConnectMacPage challenge={challenge} /> : <BrokenConnectMac />;
}
