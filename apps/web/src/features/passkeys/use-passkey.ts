/** Making a passkey and signing in with one: ask the server, ask the device, answer. */
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { toast } from "sonner";
import { ApiError, errorMessage } from "@/api/errors";
import { addPasskey, passkeyOptions, signInOptions, signInWithPasskey } from "@/api/generated";
import { listPasskeysQueryKey } from "@/api/generated/@tanstack/react-query.gen";
import { t } from "@/i18n";
import { deviceName } from "./device-name";
import { askCredential, createCredential } from "./webauthn";

/** A passkey failure in words: the device's refusals carry a name, the server's a sentence. */
export function passkeyProblem(error: unknown) {
  if (error instanceof ApiError)
    return error.message === "that passkey did not work"
      ? t("passkey.refused")
      : errorMessage(error);
  const name = error instanceof Error ? error.name : "";
  if (name === "InvalidStateError") return t("passkey.already");
  if (name === "NotAllowedError" || name === "AbortError") return t("passkey.cancelled");
  return errorMessage(error);
}

export function usePasskeySignIn() {
  return useMutation({
    meta: { quiet: true },
    mutationFn: async () => {
      const { data: asked } = await signInOptions({ throwOnError: true });
      const credential = await askCredential(asked.options as Record<string, unknown>);
      const { data } = await signInWithPasskey({
        body: { question: asked.question, credential },
        throwOnError: true,
      });
      return data;
    },
  });
}

export function useAddPasskey() {
  const client = useQueryClient();
  return useMutation({
    meta: { quiet: true },
    mutationFn: async () => {
      const { data: asked } = await passkeyOptions({ throwOnError: true });
      const credential = await createCredential(asked.options as Record<string, unknown>);
      await addPasskey({
        body: { question: asked.question, credential, name: deviceName() },
        throwOnError: true,
      });
    },
    onSuccess: () => {
      toast.success(t("passkey.toast.added"));
      return client.invalidateQueries({ queryKey: listPasskeysQueryKey() });
    },
    onError: (error) => toast.error(passkeyProblem(error)),
  });
}
