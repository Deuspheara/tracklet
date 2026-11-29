import { createFileRoute, useRouter } from "@tanstack/react-router";
import { z } from "zod";
import { keptInvitation } from "@/features/auth/email-link";
import { SignInPage } from "@/features/auth/sign-in-page";
import { safeNext } from "@/features/session/next-path";
import { fullPath } from "@/lib/paths";

export const Route = createFileRoute("/sign-in")({
  validateSearch: z.object({ next: z.string().optional().catch(undefined) }),
  component: SignIn,
});

function SignIn() {
  const { next } = Route.useSearch();
  const { history } = useRouter();
  return (
    <SignInPage
      onSignedIn={() => history.push(fullPath(keptInvitation() ? "/invite" : safeNext(next)))}
    />
  );
}
