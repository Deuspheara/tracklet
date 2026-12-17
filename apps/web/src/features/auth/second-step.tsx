/** The step after the mailed code, for an account that asked for two-step verification. */
import { useMutation } from "@tanstack/react-query";
import { useState } from "react";
import { ApiError, errorMessage } from "@/api/errors";
import type { SessionInfo } from "@/api/generated";
import { finishSignInMutation } from "@/api/generated/@tanstack/react-query.gen";
import { t } from "@/i18n";
import { AUTH_BUTTON, AUTH_FIELD, Problem } from "./auth-card";

/** The ticket of a refusal that asks for the second step, or null for any other refusal. */
export function secondStepTicket(error: unknown): string | null {
  if (!(error instanceof ApiError) || error.status !== 403) return null;
  const body = error.body;
  if (typeof body !== "object" || body === null || !("second_factor" in body)) return null;
  return typeof body.second_factor === "string" ? body.second_factor : null;
}

export function SecondStep({
  ticket,
  onBack,
  onSignedIn,
}: {
  ticket: string;
  onBack: () => void;
  onSignedIn: (session: SessionInfo) => void;
}) {
  const [code, setCode] = useState("");
  const [empty, setEmpty] = useState(false);
  const finish = useMutation({ ...finishSignInMutation(), meta: { quiet: true } });
  const submit = () => {
    if (!code.trim()) return setEmpty(true);
    setEmpty(false);
    finish.mutate(
      { body: { second_factor: ticket, code: code.trim() } },
      { onSuccess: onSignedIn },
    );
  };
  return (
    <form
      noValidate
      className="flex w-full flex-col items-center gap-3"
      onSubmit={(event) => {
        event.preventDefault();
        submit();
      }}
    >
      <p className="mb-3 text-fg-tertiary">{t("auth.second.hint")}</p>
      <input
        // biome-ignore lint/a11y/noAutofocus: the only thing on the page
        autoFocus
        aria-label={t("auth.second.label")}
        autoComplete="one-time-code"
        placeholder="123456"
        value={code}
        onChange={(event) => setCode(event.target.value)}
        className={`${AUTH_FIELD} text-center font-mono tracking-widest`}
      />
      <Problem>
        {empty ? t("auth.second.invalid") : finish.error ? errorMessage(finish.error) : undefined}
      </Problem>
      <button type="submit" disabled={finish.isPending} className={AUTH_BUTTON}>
        {finish.isPending ? t("auth.code.checking") : t("auth.signIn")}
      </button>
      <button type="button" onClick={onBack} className="mt-5 font-medium text-fg">
        {t("auth.back")}
      </button>
    </form>
  );
}
