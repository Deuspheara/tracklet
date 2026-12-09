/** A date field that saves whole dates only: a half-typed one is not "no date". */
import { type ComponentProps, useState } from "react";
import { dayToInput, inputToDay } from "@/lib/dates";
import { TextInput } from "./form";

export function DateInput({
  value,
  onSave,
  ...props
}: Omit<ComponentProps<"input">, "value" | "onChange" | "type"> & {
  /** A day number. */
  value: number | null;
  onSave: (day: number | null) => void;
}) {
  // What is being typed, and the day last handed over for it.
  const [typed, setTyped] = useState<{ text: string; saved: number | null } | null>(null);
  return (
    <TextInput
      {...props}
      type="date"
      value={typed?.text ?? (value === null ? "" : dayToInput(value))}
      onChange={(e) => {
        const text = e.target.value;
        let saved = typed ? typed.saved : value;
        // A year being typed passes through 0002, 0020 and 0202. An empty value with bad input
        // is a date with a part still missing.
        const day = text >= "1000" ? inputToDay(text) : null;
        const cleared = text === "" && !e.target.validity.badInput;
        if ((day !== null || cleared) && day !== saved) {
          saved = day;
          onSave(day);
        }
        setTyped({ text, saved });
      }}
      onBlur={() => setTyped(null)}
    />
  );
}
