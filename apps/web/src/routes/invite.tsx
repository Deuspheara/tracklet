import { createFileRoute, useNavigate } from "@tanstack/react-router";
import { InvitationPage } from "@/features/auth/invitation-page";
import { requireSession } from "@/features/session/require-session";
import { t } from "@/i18n";
import { useTitle } from "@/lib/use-title";

export const Route = createFileRoute("/invite")({
  beforeLoad: ({ context }) => requireSession(context.queryClient),
  component: Invite,
});

function Invite() {
  useTitle(t("chrome.title.invitation"));
  const navigate = useNavigate();
  return <InvitationPage onDone={() => void navigate({ to: "/" })} />;
}
