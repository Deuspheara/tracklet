/** A mailed invitation, for the person signed in with the invited address. */
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { z } from "zod";
import { core } from "@/api/core";
import { errorMessage } from "@/api/errors";
import { sessionQuery, useSignOut } from "@/features/session/session";
import { t } from "@/i18n";
import { AUTH_BUTTON, AuthCard, Problem } from "./auth-card";
import { dropInvitation, keptInvitation } from "./email-link";

const joined = z.object({ workspace_id: z.string() });

export function InvitationPage({ onDone }: { onDone: () => void }) {
  const token = keptInvitation();
  const client = useQueryClient();
  const { data: session } = useQuery(sessionQuery());
  // The invitation stays for the other address.
  const signOut = useSignOut({ keepInvitation: true });
  const accept = useMutation({
    mutationFn: () => core("POST", "/invitations/accept", joined, { token }),
    meta: { quiet: true },
    onSuccess: () => {
      dropInvitation();
      // Forgotten, so that the next page asks again and finds the workspace joined.
      client.removeQueries({ queryKey: sessionQuery().queryKey });
      onDone();
    },
  });
  return (
    <AuthCard title={t("auth.invite.title")}>
      {!token ? (
        <p className="text-fg-tertiary">{t("auth.invite.open")}</p>
      ) : (
        <>
          <p className="text-fg-secondary">
            {t("auth.invite.signedInAs", { email: session?.account.email ?? "" })}
          </p>
          <Problem>{accept.error ? errorMessage(accept.error) : undefined}</Problem>
          <button
            type="button"
            className={AUTH_BUTTON}
            disabled={accept.isPending}
            onClick={() => accept.mutate()}
          >
            {t("auth.invite.join")}
          </button>
          <button type="button" className="mt-5 font-medium text-fg" onClick={() => signOut()}>
            {t("auth.invite.otherAddress")}
          </button>
        </>
      )}
      <button
        type="button"
        className="font-medium text-fg-tertiary"
        onClick={() => {
          dropInvitation();
          onDone();
        }}
      >
        {t("auth.invite.later")}
      </button>
    </AuthCard>
  );
}
