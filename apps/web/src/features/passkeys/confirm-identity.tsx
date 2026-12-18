/** Signing in again, without leaving the page, before a passkey is added, renamed or removed. */
import { zodResolver } from "@hookform/resolvers/zod";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { useForm } from "react-hook-form";
import { errorMessage } from "@/api/errors";
import type { SessionInfo } from "@/api/generated";
import { requestCodeMutation, verifyCodeMutation } from "@/api/generated/@tanstack/react-query.gen";
import { TextInput } from "@/components/tracklet/form";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogDescription, DialogTitle } from "@/components/ui/dialog";
import { codeSchema } from "@/features/auth/sign-in-schema";
import { sessionQuery } from "@/features/session/session";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { passkeyProblem, usePasskeySignIn } from "./use-passkey";

export function ConfirmIdentity({
  open,
  onOpenChange,
  ...props
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  hasPasskey: boolean;
  onConfirmed: () => void;
}) {
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="gap-3 p-5 sm:max-w-sm">
        <DialogTitle>{t("passkey.confirm.title")}</DialogTitle>
        <DialogDescription>{t("passkey.confirm.description")}</DialogDescription>
        {/* Base UI keeps this mounted while the dialog fades out, then drops it. */}
        <Ways {...props} />
      </DialogContent>
    </Dialog>
  );
}

function Ways({ hasPasskey, onConfirmed }: { hasPasskey: boolean; onConfirmed: () => void }) {
  const { session } = useWorkspace();
  const client = useQueryClient();
  const passkey = usePasskeySignIn();
  const send = useMutation({ ...requestCodeMutation(), meta: { quiet: true } });
  const verify = useMutation({ ...verifyCodeMutation(), meta: { quiet: true } });
  const [sent, setSent] = useState(false);
  const form = useForm({ resolver: zodResolver(codeSchema), defaultValues: { code: "" } });
  const email = session.account.email;
  const signedIn = (next: SessionInfo) => {
    // A passkey of another account signs that one in: start over as them.
    if (next.account.id !== session.account.id) return window.location.reload();
    client.setQueryData(sessionQuery().queryKey, next);
    onConfirmed();
  };

  if (sent) {
    return (
      <form
        noValidate
        className="flex flex-col gap-2"
        onSubmit={form.handleSubmit(({ code }) =>
          verify.mutate({ body: { email, code } }, { onSuccess: signedIn }),
        )}
      >
        <p className="text-fg-secondary">{t("auth.code.sent", { email })}</p>
        <TextInput
          autoFocus
          aria-label={t("auth.code.label")}
          autoComplete="one-time-code"
          inputMode="numeric"
          placeholder="123456"
          className="h-9 text-center font-mono tracking-widest"
          {...form.register("code")}
        />
        <Failure
          said={
            form.formState.errors.code?.message ??
            (verify.error ? errorMessage(verify.error) : undefined)
          }
        />
        <Button type="submit" disabled={verify.isPending}>
          {t("passkey.confirm.continue")}
        </Button>
      </form>
    );
  }
  return (
    <div className="mt-1 flex flex-col gap-2">
      {hasPasskey && (
        <Button
          disabled={passkey.isPending}
          onClick={() => passkey.mutate(undefined, { onSuccess: signedIn })}
        >
          {t("passkey.confirm.passkey")}
        </Button>
      )}
      <Button
        variant={hasPasskey ? "outline" : "default"}
        disabled={send.isPending}
        onClick={() => send.mutate({ body: { email } }, { onSuccess: () => setSent(true) })}
      >
        {t("passkey.confirm.mail")}
      </Button>
      <Failure
        said={
          passkey.error
            ? passkeyProblem(passkey.error)
            : send.error
              ? errorMessage(send.error)
              : undefined
        }
      />
    </div>
  );
}

function Failure({ said }: { said: string | undefined }) {
  return said ? (
    <p role="alert" className="text-xs text-danger">
      {said}
    </p>
  ) : null;
}
