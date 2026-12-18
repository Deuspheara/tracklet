/** A mailed sign-in link: shows whose it is and signs in only when asked. */
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { errorMessage } from "@/api/errors";
import { followLinkMutation, peekLinkMutation } from "@/api/generated/@tanstack/react-query.gen";
import { offerPasskey } from "@/features/passkeys/offer";
import { sessionQuery } from "@/features/session/session";
import { t } from "@/i18n";
import { AUTH_BUTTON, AuthCard, Problem } from "./auth-card";
import { dropSignInToken, keptSignInToken } from "./email-link";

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
  const failed = follow.error ?? owner.error;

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
          <Problem>{failed ? errorMessage(failed) : undefined}</Problem>
          <button
            type="button"
            className={AUTH_BUTTON}
            disabled={!owner.data || follow.isPending}
            onClick={() =>
              follow.mutate(
                { body: { token } },
                {
                  onSuccess: (session) => {
                    dropSignInToken();
                    offerPasskey();
                    client.setQueryData(sessionQuery().queryKey, session);
                    onDone();
                  },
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
