/**
 * Where the buyer of the plan lives, asked where that changes who sells it. Their word is taken:
 * nothing is guessed from who they are or where they connect from.
 */
import { useId } from "react";
import { t } from "@/i18n";

export function Residence({
  outside,
  onChange,
}: {
  /** Outside the European Union. */
  outside: boolean;
  onChange: (outside: boolean) => void;
}) {
  const name = useId();
  const option = (value: boolean) => (
    <label className="flex items-center gap-2">
      <input
        type="radio"
        name={name}
        checked={outside === value}
        onChange={() => onChange(value)}
      />
      {t(value ? "billing.residence.outside" : "billing.residence.eu")}
    </label>
  );
  return (
    <fieldset className="mb-3 flex flex-col gap-1 text-fg-secondary">
      <legend className="mb-1 font-medium text-fg">{t("billing.residence")}</legend>
      {option(false)}
      {option(true)}
      {outside && <p className="text-xs text-fg-tertiary">{t("billing.residence.outside.text")}</p>}
    </fieldset>
  );
}
