/** The field for a number of seats. */
import { TextInput } from "@/components/tracklet/form";
import { t } from "@/i18n";

/** The most the server takes in one subscription. */
const MOST = 1000;

/** The number typed, or null while it is not one the server takes. */
export function seatsIn(text: string): number | null {
  const n = Number(text);
  return text.trim() !== "" && Number.isInteger(n) && n >= 1 && n <= MOST ? n : null;
}

export function SeatCount({
  value,
  onChange,
  autoFocus,
}: {
  value: string;
  onChange: (value: string) => void;
  autoFocus?: boolean;
}) {
  return (
    <TextInput
      type="number"
      inputMode="numeric"
      min={1}
      max={MOST}
      step={1}
      className="w-24 tabular-nums"
      aria-label={t("billing.team.seats")}
      aria-invalid={seatsIn(value) === null}
      value={value}
      autoFocus={autoFocus}
      onChange={(e) => onChange(e.target.value)}
    />
  );
}
