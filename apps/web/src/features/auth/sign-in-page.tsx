/** The desktop's sign-in: an address, then the code that was mailed to it. */
import { zodResolver } from "@hookform/resolvers/zod";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { useForm } from "react-hook-form";
import { errorMessage } from "@/api/errors";
import type { SessionInfo } from "@/api/generated";
import {
  authOptionsOptions,
  devSignInMutation,
  requestCodeMutation,
  verifyCodeMutation,
} from "@/api/generated/@tanstack/react-query.gen";
import { sessionQuery } from "@/features/session/session";
import { t } from "@/i18n";
import { AUTH_BUTTON, AUTH_FIELD, AuthCard, Problem } from "./auth-card";
import { SecondStep, secondStepTicket } from "./second-step";
import { codeSchema, emailSchema } from "./sign-in-schema";

export function SignInPage({ onSignedIn }: { onSignedIn: () => void }) {
  const [email, setEmail] = useState<string | null>(null);
  const [ticket, setTicket] = useState<string | null>(null);
  const client = useQueryClient();
  const signedIn = (session: SessionInfo) => {
    client.setQueryData(sessionQuery().queryKey, session);
    onSignedIn();
  };
  if (email !== null && ticket !== null) {
    return (
      <AuthCard title={t("auth.second.title")}>
        <SecondStep
          ticket={ticket}
          onBack={() => {
            setTicket(null);
            setEmail(null);
          }}
          onSignedIn={signedIn}
        />
      </AuthCard>
    );
  }
  return email === null ? (
    <AuthCard title={t("auth.email.title")}>
      <EmailStep onSent={setEmail} onSignedIn={signedIn} />
      {/* The server's own page, outside the app: a plain link, not a route. */}
      <a href="/terms" className="mt-5 text-xs text-fg-tertiary underline hover:text-fg">
        {t("legal.terms")}
      </a>
    </AuthCard>
  ) : (
    <AuthCard title={t("auth.code.title")}>
      <CodeStep
        email={email}
        onBack={() => setEmail(null)}
        onSignedIn={signedIn}
        onSecondStep={setTicket}
      />
    </AuthCard>
  );
}

function EmailStep({
  onSent,
  onSignedIn,
}: {
  onSent: (email: string) => void;
  onSignedIn: (session: SessionInfo) => void;
}) {
  const options = useQuery(authOptionsOptions());
  const send = useMutation({ ...requestCodeMutation(), meta: { quiet: true } });
  const develop = useMutation({ ...devSignInMutation(), meta: { quiet: true } });
  const form = useForm({ resolver: zodResolver(emailSchema), defaultValues: { email: "" } });
  const failed = send.error ?? develop.error;

  return (
    <form
      noValidate
      className="flex w-full flex-col items-center gap-3"
      onSubmit={form.handleSubmit(({ email }) =>
        send.mutate({ body: { email } }, { onSuccess: () => onSent(email) }),
      )}
    >
      <input
        // biome-ignore lint/a11y/noAutofocus: the only thing on the page
        autoFocus
        type="email"
        autoComplete="email"
        aria-label={t("auth.email.label")}
        placeholder={t("auth.email.placeholder")}
        className={AUTH_FIELD}
        {...form.register("email")}
      />
      <Problem>
        {form.formState.errors.email?.message ?? (failed ? errorMessage(failed) : undefined)}
      </Problem>
      <button type="submit" disabled={send.isPending} className={AUTH_BUTTON}>
        {send.isPending ? t("auth.email.sending") : t("auth.email.submit")}
      </button>
      {options.data?.dev_sign_in && (
        <button
          type="button"
          disabled={develop.isPending}
          className="mt-3 font-medium text-fg-tertiary hover:text-fg"
          onClick={form.handleSubmit(({ email }) =>
            develop.mutate({ body: { email } }, { onSuccess: onSignedIn }),
          )}
        >
          {t("auth.email.dev")}
        </button>
      )}
    </form>
  );
}

function CodeStep({
  email,
  onBack,
  onSignedIn,
  onSecondStep,
}: {
  email: string;
  onBack: () => void;
  onSignedIn: (session: SessionInfo) => void;
  onSecondStep: (ticket: string) => void;
}) {
  const verify = useMutation({ ...verifyCodeMutation(), meta: { quiet: true } });
  const form = useForm({ resolver: zodResolver(codeSchema), defaultValues: { code: "" } });
  return (
    <form
      noValidate
      className="flex w-full flex-col items-center gap-3"
      onSubmit={form.handleSubmit(({ code }) =>
        verify.mutate(
          { body: { email, code } },
          {
            onSuccess: onSignedIn,
            onError: (error) => {
              const ticket = secondStepTicket(error);
              if (ticket) onSecondStep(ticket);
            },
          },
        ),
      )}
    >
      <p className="mb-3 text-fg-tertiary">{t("auth.code.sent", { email })}</p>
      <input
        // biome-ignore lint/a11y/noAutofocus: the only thing on the page
        autoFocus
        aria-label={t("auth.code.label")}
        autoComplete="one-time-code"
        inputMode="numeric"
        placeholder="123456"
        className={`${AUTH_FIELD} text-center font-mono tracking-widest`}
        {...form.register("code")}
      />
      <Problem>
        {form.formState.errors.code?.message ??
          (verify.error && !secondStepTicket(verify.error)
            ? errorMessage(verify.error)
            : undefined)}
      </Problem>
      <button type="submit" disabled={verify.isPending} className={AUTH_BUTTON}>
        {verify.isPending ? t("auth.code.checking") : t("auth.signIn")}
      </button>
      <button type="button" onClick={onBack} className="mt-5 font-medium text-fg">
        {t("auth.back")}
      </button>
    </form>
  );
}
