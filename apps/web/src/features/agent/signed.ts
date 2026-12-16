/** Who prepared a change and who validated it, as the server says it. Pure. */
import { z } from "zod";
import type { Signature } from "@/api/generated";
import { t } from "@/i18n";

export const signature = z.object({
  prepared_by: z.enum(["assistant", "key", "app"]),
  prepared_name: z.string().nullish(),
  for_name: z.string().nullish(),
  validated_by: z.string().nullish(),
  how: z.enum(["approved", "approved_edited", "batch", "automatic"]).nullish(),
  at: z.number().nullish(),
});

/** The line under an agent's change; `null` when nothing was recorded: nothing is made up. */
export function signatureWords(signed: Signature | null | undefined): string | null {
  if (!signed) return null;
  const by =
    signed.prepared_name ??
    {
      assistant: t("agent.signature.assistant"),
      key: t("agent.signature.key"),
      app: t("agent.signature.app"),
    }[signed.prepared_by];
  // A missing name is an account that was deleted since.
  const former = t("agent.signature.former");
  const prepared = t("agent.signature.prepared", { by, name: signed.for_name ?? former });
  if (!signed.how) return prepared;
  if (signed.how === "automatic") return `${prepared}, ${t("agent.signature.automatic")}`;
  const name = signed.validated_by ?? former;
  const validated = {
    approved: t("agent.signature.approved", { name }),
    approved_edited: t("agent.signature.approvedEdited", { name }),
    batch: t("agent.signature.batch", { name }),
  }[signed.how];
  return `${prepared}, ${validated}`;
}
