/** A person's passkeys, on their profile: add, rename, remove. */
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { KeyRound } from "lucide-react";
import { useState } from "react";
import { errorStatus } from "@/api/errors";
import {
  authOptionsOptions,
  listPasskeysOptions,
  listPasskeysQueryKey,
  removePasskeyMutation,
  renamePasskeyMutation,
} from "@/api/generated/@tanstack/react-query.gen";
import { ConfirmButton, EditableText } from "@/components/tracklet/form";
import { List, Row, Section } from "@/components/tracklet/page";
import { Button } from "@/components/ui/button";
import { sessionQuery, useLeave } from "@/features/session/session";
import { t } from "@/i18n";
import { ago, formatDate } from "@/lib/dates";
import { ConfirmIdentity } from "./confirm-identity";
import { useAddPasskey } from "./use-passkey";
import { passkeysSupported } from "./webauthn";

export function PasskeySection() {
  const client = useQueryClient();
  const leave = useLeave();
  const available = useQuery(authOptionsOptions()).data?.passkeys === true;
  const list = useQuery({ ...listPasskeysOptions(), enabled: available });
  const refresh = () => client.invalidateQueries({ queryKey: listPasskeysQueryKey() });
  const add = useAddPasskey();
  const [confirming, setConfirming] = useState(false);
  const rename = useMutation({ ...renamePasskeyMutation(), onSettled: refresh });
  const remove = useMutation({
    ...removePasskeyMutation(),
    // Removing the passkey this browser signed in with signs it out.
    onSuccess: () =>
      client.fetchQuery({ ...sessionQuery(), staleTime: 0 }).then(refresh, (error) => {
        if (errorStatus(error) === 401) return leave();
      }),
  });
  if (!available || !list.data) return null;
  const { passkeys, can_add } = list.data;
  return (
    <Section
      title={t("passkey.title")}
      description={t("passkey.description")}
      actions={
        passkeysSupported() && (
          <Button
            variant="outline"
            disabled={add.isPending}
            onClick={async () => {
              // The page may be older than the ten minutes the server allows.
              const now = await list.refetch();
              if (now.data?.can_add ?? can_add) add.mutate();
              else setConfirming(true);
            }}
          >
            {t("passkey.add")}
          </Button>
        )
      }
    >
      <List empty={t("passkey.none")}>
        {passkeys.map((key) => (
          <Row key={key.id}>
            <KeyRound size={16} className="shrink-0 text-fg-tertiary" />
            <div className="min-w-0 flex-1">
              <EditableText
                aria-label={t("passkey.name")}
                maxLength={80}
                className="-ml-2.5 w-full max-w-72 border-transparent bg-transparent px-2.5 font-medium hover:border-strong"
                value={key.name}
                onSave={(name) => rename.mutate({ path: { passkey: key.id }, body: { name } })}
              />
              <p className="text-xs text-fg-tertiary">
                {key.used_at
                  ? t("passkey.used", {
                      date: formatDate(key.created_at),
                      when: ago(key.used_at),
                    })
                  : t("passkey.added", { date: formatDate(key.created_at) })}
              </p>
            </div>
            <ConfirmButton
              title={t("passkey.remove.title")}
              description={t("passkey.remove.description", { name: key.name })}
              confirm={t("passkey.remove")}
              onConfirm={() => remove.mutate({ path: { passkey: key.id } })}
              trigger={(open) => (
                <Button variant="ghost" onClick={open}>
                  {t("passkey.remove")}
                </Button>
              )}
            />
          </Row>
        ))}
      </List>
      <ConfirmIdentity
        open={confirming}
        onOpenChange={setConfirming}
        hasPasskey={passkeys.length > 0}
        onConfirmed={() => {
          setConfirming(false);
          add.mutate();
        }}
      />
    </Section>
  );
}
