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
  /** What waits for the person to confirm who they are. */
  const [waiting, setWaiting] = useState<(() => void) | null>(null);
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
  // Every change asks for a recent sign-in. It is sent at once, as the person may leave the
  // page; if the server finds the sign-in too old, they confirm and it is sent again.
  const change = (send: (refused: (error: unknown) => void) => void) => {
    const again = () =>
      send((error) => {
        if (errorStatus(error) === 403) setWaiting(() => again);
      });
    if (can_add) again();
    else setWaiting(() => again);
  };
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
              else setWaiting(() => () => add.mutate());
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
                onSave={(name) =>
                  change((onError) =>
                    rename.mutate({ path: { passkey: key.id }, body: { name } }, { onError }),
                  )
                }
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
              onConfirm={() =>
                change((onError) => remove.mutate({ path: { passkey: key.id } }, { onError }))
              }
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
        open={waiting !== null}
        onOpenChange={(open) => !open && setWaiting(null)}
        hasPasskey={passkeys.length > 0}
        onConfirmed={() => {
          setWaiting(null);
          waiting?.();
        }}
      />
    </Section>
  );
}
