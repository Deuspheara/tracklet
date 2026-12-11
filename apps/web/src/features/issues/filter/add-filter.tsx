/** "Filter": choose a field, then its values; or open a group of conditions. */

import { type ReactElement, useState } from "react";
import { t } from "@/i18n";
import { Picker } from "../pickers/picker";
import { choicesOf, FIELDS, OFFERED, type Source } from "./fields";
import type { FieldKey, Filter, Value } from "./model";
import { toggleValue } from "./model";
import { typedOption } from "./value-picker";

const GROUP = "group";

export function AddFilter({
  group,
  source,
  trigger,
  onChange,
  onAddGroup,
  asked,
}: {
  /** Set to open the menu from outside, such as by a key. */
  asked?: { open: boolean; close: () => void };
  group: Filter;
  source: Source;
  trigger: ReactElement;
  onChange: (group: Filter) => void;
  /** Absent where groups may nest no further. */
  onAddGroup?: () => void;
}) {
  const [field, setField] = useState<FieldKey | null>(null);
  const [own, setOpen] = useState(false);
  const open = own || !!asked?.open;
  const fields = OFFERED.map((key) => {
    const Icon = FIELDS[key].icon;
    return { id: key, label: FIELDS[key].label, icon: <Icon size={14} /> };
  });
  const chosen = group.clauses.find((c) => c.f === field)?.v ?? [];
  const values = field
    ? choicesOf(field, source).map((c) => ({
        id: JSON.stringify(c.value),
        label: c.label,
        icon: c.icon,
      }))
    : [];

  // A menu opened from outside starts with the fields too.
  const [wasAsked, setWasAsked] = useState(false);
  if (!!asked?.open !== wasAsked) {
    setWasAsked(!!asked?.open);
    if (asked?.open) setField(null);
  }

  const select = (id: string) => {
    if (field) {
      onChange(toggleValue(group, field, JSON.parse(id) as Value));
    } else if (id === GROUP) {
      onAddGroup?.();
      setOpen(false);
    } else {
      setField(id as FieldKey);
    }
  };

  return (
    <Picker
      multiple
      label={field ? FIELDS[field].label : t("filter.add")}
      placeholder={field ? `${FIELDS[field].label}...` : t("filter.hint")}
      options={
        field
          ? values
          : [...fields, ...(onAddGroup ? [{ id: GROUP, label: t("filter.group") }] : [])]
      }
      selected={chosen.map((v) => JSON.stringify(v))}
      onSelect={select}
      freeText={field === "title" ? typedOption : undefined}
      trigger={trigger}
      open={open}
      onOpenChange={(next) => {
        setOpen(next);
        if (!next) asked?.close();
        // Every opening starts with the fields.
        if (next) setField(null);
      }}
    />
  );
}
