/** The menu of one field's values, ticked where chosen; typed text for the content field. */

import type { ReactElement } from "react";
import { t } from "@/i18n";
import { type Option, Picker } from "../pickers/picker";
import { type Choice, FIELDS } from "./fields";
import type { FieldKey, Value } from "./model";

const id = (value: Value) => JSON.stringify(value);

export function typedOption(query: string): Option | null {
  const text = query.trim();
  return text ? { id: id({ t: text }), label: t("filter.containsText", { text }) } : null;
}

export function ValuePicker({
  field,
  choices,
  chosen,
  onToggle,
  trigger,
}: {
  field: FieldKey;
  choices: Choice[];
  chosen: Value[];
  onToggle: (value: Value) => void;
  trigger: ReactElement;
}) {
  const typed = field === "title";
  const options = typed
    ? chosen.map((v) => ({ id: id(v), label: typeof v === "object" ? v.t : String(v) }))
    : choices.map((c) => ({ id: id(c.value), label: c.label, icon: c.icon }));
  return (
    <Picker
      multiple
      label={FIELDS[field].label}
      placeholder={
        typed ? t("filter.typeWords") : t("filter.by", { field: FIELDS[field].label.toLowerCase() })
      }
      options={options}
      selected={chosen.map(id)}
      onSelect={(picked) => onToggle(JSON.parse(picked) as Value)}
      freeText={typed ? typedOption : undefined}
      trigger={trigger}
    />
  );
}
