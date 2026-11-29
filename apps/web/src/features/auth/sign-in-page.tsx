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
import { AUTH_BUTTON, AUTH_FIELD, AuthCard, Problem } from "./auth-card";
import { codeSchema, emailSchema } from "./sign-in-schema";

export function SignInPage({ onSignedIn }: { onSignedIn: () => void }) {
  const [email, setEmail] = useState<string | null>(null);
  const client = useQueryClient();
  const signedIn = (session: SessionInfo) => {
    client.setQueryData(sessionQuery().queryKey, session);
    onSignedIn();
  };
  return email === null ? (
    <AuthCard title="What’s your email address?">
      <EmailStep onSent={setEmail} onSignedIn={signedIn} />
    </AuthCard>
  ) : (
    <AuthCard title="Check your email">
      <CodeStep email={email} onBack={() => setEmail(null)} onSignedIn={signedIn} />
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
        aria-label="Email address"
        placeholder="Enter your email address..."
        className={AUTH_FIELD}
        {...form.register("email")}
      />
      <Problem>
        {form.formState.errors.email?.message ?? (failed ? errorMessage(failed) : undefined)}
      </Problem>
      <button type="submit" disabled={send.isPending} className={AUTH_BUTTON}>
        {send.isPending ? "Sending..." : "Continue with email"}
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
          Sign in without a code (development server)
        </button>
      )}
    </form>
  );
}

function CodeStep({
  email,
  onBack,
  onSignedIn,
}: {
  email: string;
  onBack: () => void;
  onSignedIn: (session: SessionInfo) => void;
}) {
  const verify = useMutation({ ...verifyCodeMutation(), meta: { quiet: true } });
  const form = useForm({ resolver: zodResolver(codeSchema), defaultValues: { code: "" } });
  return (
    <form
      noValidate
      className="flex w-full flex-col items-center gap-3"
      onSubmit={form.handleSubmit(({ code }) =>
        verify.mutate({ body: { email, code } }, { onSuccess: onSignedIn }),
      )}
    >
      <p className="mb-3 text-fg-tertiary">If {email} can sign in, we sent it a code.</p>
      <input
        // biome-ignore lint/a11y/noAutofocus: the only thing on the page
        autoFocus
        aria-label="Sign-in code"
        autoComplete="one-time-code"
        inputMode="numeric"
        placeholder="123456"
        className={`${AUTH_FIELD} text-center font-mono tracking-widest`}
        {...form.register("code")}
      />
      <Problem>
        {form.formState.errors.code?.message ??
          (verify.error ? errorMessage(verify.error) : undefined)}
      </Problem>
      <button type="submit" disabled={verify.isPending} className={AUTH_BUTTON}>
        {verify.isPending ? "Checking..." : "Sign in"}
      </button>
      <button type="button" onClick={onBack} className="mt-5 font-medium text-fg">
        Back to login
      </button>
    </form>
  );
}
