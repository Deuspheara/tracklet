/** A mailed invitation, for the person signed in with the invited address. */
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { z } from "zod";
import { core } from "@/api/core";
import { errorMessage } from "@/api/errors";
import { sessionQuery, useSignOut } from "@/features/session/session";
import { AUTH_BUTTON, AuthCard, Problem } from "./auth-card";
import { dropInvitation, keptInvitation } from "./email-link";

const joined = z.object({ workspace_id: z.string() });

export function InvitationPage({ onDone }: { onDone: () => void }) {
  const token = keptInvitation();
  const client = useQueryClient();
  const { data: session } = useQuery(sessionQuery());
  const signOut = useSignOut();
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
    <AuthCard title="Accept your invitation">
      {!token ? (
        <p className="text-fg-tertiary">Open the link in the invitation mail again.</p>
      ) : (
        <>
          <p className="text-fg-secondary">You are signed in as {session?.account.email}.</p>
          <Problem>{accept.error ? errorMessage(accept.error) : undefined}</Problem>
          <button
            type="button"
            className={AUTH_BUTTON}
            disabled={accept.isPending}
            onClick={() => accept.mutate()}
          >
            Join the workspace
          </button>
          <button type="button" className="mt-5 font-medium text-fg" onClick={() => signOut()}>
            Use another address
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
        Not now
      </button>
    </AuthCard>
  );
}
