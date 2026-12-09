import { createFileRoute, useNavigate } from "@tanstack/react-router";
import { InvitationPage } from "@/features/auth/invitation-page";
import { requireSession } from "@/features/session/require-session";
import { useTitle } from "@/lib/use-title";

export const Route = createFileRoute("/invite")({
  beforeLoad: ({ context }) => requireSession(context.queryClient),
  component: Invite,
});

function Invite() {
  useTitle("Invitation");
  const navigate = useNavigate();
  return <InvitationPage onDone={() => void navigate({ to: "/" })} />;
}
