/** After a sign-in by mail, once: would they like a passkey? */
import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { authOptionsOptions, listPasskeysOptions } from "@/api/generated/@tanstack/react-query.gen";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogDescription, DialogTitle } from "@/components/ui/dialog";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { closeOffer, offerWanted } from "./offer";
import { useAddPasskey } from "./use-passkey";
import { passkeysSupported } from "./webauthn";

export function PasskeyOffer() {
  const account = useWorkspace().session.account.id;
  const [wanted, setWanted] = useState(() => passkeysSupported() && offerWanted(account));
  const available = useQuery({ ...authOptionsOptions(), enabled: wanted }).data?.passkeys === true;
  const list = useQuery({ ...listPasskeysOptions(), enabled: wanted && available });
  const add = useAddPasskey();
  const open = wanted && list.data?.passkeys.length === 0 && list.data.can_add;
  const close = () => {
    closeOffer(account);
    setWanted(false);
  };
  return (
    <Dialog open={open} onOpenChange={(next) => !next && close()}>
      <DialogContent showCloseButton={false} className="gap-3 p-5 sm:max-w-sm">
        <DialogTitle>{t("passkey.offer.title")}</DialogTitle>
        <DialogDescription>{t("passkey.offer.description")}</DialogDescription>
        <div className="mt-1 flex justify-end gap-2">
          <Button variant="outline" onClick={close}>
            {t("passkey.offer.later")}
          </Button>
          <Button
            disabled={add.isPending}
            onClick={() => add.mutate(undefined, { onSuccess: close })}
          >
            {t("passkey.offer.create")}
          </Button>
        </div>
      </DialogContent>
    </Dialog>
  );
}
