import { createFileRoute, useNavigate } from "@tanstack/react-router";
import { keptInvitation } from "@/features/auth/email-link";
import { SignInLinkPage } from "@/features/auth/sign-in-link-page";
import { t } from "@/i18n";
import { useTitle } from "@/lib/use-title";

export const Route = createFileRoute("/link")({ component: Link });

function Link() {
  useTitle(t("auth.signIn"));
  const navigate = useNavigate();
  return (
    <SignInLinkPage
      onDone={() => void navigate({ to: keptInvitation() ? "/invite" : "/" })}
      onGiveUp={() => void navigate({ to: "/sign-in" })}
    />
  );
}
