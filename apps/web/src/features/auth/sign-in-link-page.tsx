/** A mailed sign-in link: shows whose it is and signs in only when asked. */
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { errorMessage } from "@/api/errors";
import type { SessionInfo } from "@/api/generated";
import { followLinkMutation, peekLinkMutation } from "@/api/generated/@tanstack/react-query.gen";
import { sessionQuery } from "@/features/session/session";
import { t } from "@/i18n";
import { AUTH_BUTTON, AuthCard, Problem } from "./auth-card";
import { dropSignInToken, keptSignInToken } from "./email-link";
import { SecondStep, secondStepTicket } from "./second-step";

export function SignInLinkPage({
  onDone,
  onGiveUp,
}: {
  onDone: () => void;
  /** To sign in some other way. */
  onGiveUp: () => void;
}) {
  const token = keptSignInToken();
  const client = useQueryClient();
  const peek = peekLinkMutation();
  const owner = useQuery({
    queryKey: ["sign-in-link", token],
    queryFn: async (context) =>
      // biome-ignore lint/style/noNonNullAssertion: enabled only with a token
      peek.mutationFn!({ body: { token: token! } }, context as never),
    enabled: !!token,
    retry: false,
  });
  const follow = useMutation({ ...followLinkMutation(), meta: { quiet: true } });
  const [ticket, setTicket] = useState<string | null>(null);
  const failed = follow.error ?? owner.error;
  const signedIn = (session: SessionInfo) => {
    dropSignInToken();
    client.setQueryData(sessionQuery().queryKey, session);
    onDone();
  };

  if (ticket !== null) {
    return (
      <AuthCard title={t("auth.second.title")}>
        <SecondStep
          ticket={ticket}
          onBack={() => {
            dropSignInToken();
            onGiveUp();
          }}
          onSignedIn={signedIn}
        />
      </AuthCard>
    );
  }
  return (
    <AuthCard title={t("auth.link.title")}>
      {!token ? (
        <p className="text-fg-tertiary">{t("auth.link.used")}</p>
      ) : (
        <>
          {owner.data && (
            <p className="text-fg-secondary">
              {t("auth.link.confirm", { email: owner.data.email })}
            </p>
          )}
          <Problem>
            {failed && !secondStepTicket(failed) ? errorMessage(failed) : undefined}
          </Problem>
          <button
            type="button"
            className={AUTH_BUTTON}
            disabled={!owner.data || follow.isPending}
            onClick={() =>
              follow.mutate(
                { body: { token } },
                {
                  onSuccess: signedIn,
                  onError: (error) => setTicket(secondStepTicket(error)),
                },
              )
            }
          >
            {t("auth.signIn")}
          </button>
        </>
      )}
      <button
        type="button"
        className="mt-5 font-medium text-fg"
        onClick={() => {
          dropSignInToken();
          onGiveUp();
        }}
      >
        {t("auth.back")}
      </button>
    </AuthCard>
  );
}
