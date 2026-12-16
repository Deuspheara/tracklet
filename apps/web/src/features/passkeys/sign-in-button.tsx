import type { SessionInfo } from "@/api/generated";
import { AUTH_BUTTON, Problem } from "@/features/auth/auth-card";
import { t } from "@/i18n";
import { passkeyProblem, usePasskeySignIn } from "./use-passkey";

export function PasskeySignIn({ onSignedIn }: { onSignedIn: (session: SessionInfo) => void }) {
  const signIn = usePasskeySignIn();
  return (
    <div className="flex w-full flex-col items-center gap-3">
      <p className="flex w-full items-center gap-3 text-xs text-fg-quaternary">
        <span className="h-px flex-1 bg-border" />
        {t("passkey.or")}
        <span className="h-px flex-1 bg-border" />
      </p>
      <button
        type="button"
        disabled={signIn.isPending}
        className={AUTH_BUTTON}
        onClick={() => signIn.mutate(undefined, { onSuccess: onSignedIn })}
      >
        {signIn.isPending ? t("passkey.signingIn") : t("passkey.signIn")}
      </button>
      <Problem>{signIn.error ? passkeyProblem(signIn.error) : undefined}</Problem>
    </div>
  );
}
