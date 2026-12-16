/** "Filter notifications by": a property, then its value; the choices in force sit beside it. */

import { Bell, Box, CircleDot, ListFilter, SignalHigh, Users, X } from "lucide-react";
import { useState } from "react";
import { IconButton } from "@/components/tracklet/icon-button";
import {
  priorityOptions,
  projectOptions,
  statusKindOptions,
} from "@/features/issues/pickers/options";
import { type Option, Picker } from "@/features/issues/pickers/picker";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { AGENTS, DIMENSIONS, type Dimension, type InboxFilter, PEOPLE, picked } from "./filter";
import { KINDS } from "./priority";

const ICONS: Record<Dimension, typeof Bell> = {
  kind: Bell,
  project: Box,
  priority: SignalHigh,
  status: CircleDot,
  from: Users,
};

export function useFilterChoices(): Record<Dimension, Option[]> {
  const { directory } = useWorkspace();
  return {
    kind: KINDS.map(([id, label]) => ({ id: String(id), label })),
    project: projectOptions(directory),
    priority: priorityOptions,
    status: statusKindOptions,
    from: [
      { id: PEOPLE, label: t("inbox.anyPerson") },
      { id: AGENTS, label: t("inbox.anyAgent") },
      ...directory.users.map((u) => ({ id: u.id, label: u.name })),
    ],
  };
}

export function InboxFilterMenu({
  value,
  onChange,
  open,
  onOpenChange,
}: {
  value: InboxFilter;
  onChange: (next: InboxFilter) => void;
  open: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  const [dimension, setDimension] = useState<Dimension | null>(null);
  const choices = useFilterChoices();
  const properties = (Object.keys(DIMENSIONS) as Dimension[]).map((id) => {
    const Icon = ICONS[id];
    return { id, label: DIMENSIONS[id], icon: <Icon size={14} /> };
  });
  return (
    <Picker
      multiple
      label={dimension ? DIMENSIONS[dimension] : t("inbox.filter.by")}
      placeholder={
        dimension
          ? t("inbox.filter.propertyHint", { property: DIMENSIONS[dimension] })
          : t("inbox.filter.byHint")
      }
      options={dimension ? choices[dimension] : properties}
      selected={dimension && value[dimension] !== undefined ? [value[dimension]] : []}
      onSelect={(id) => {
        if (!dimension) setDimension(id as Dimension);
        else {
          onChange(picked(value, dimension, id));
          onOpenChange(false);
        }
      }}
      open={open}
      onOpenChange={(next) => {
        // Every opening starts with the properties.
        setDimension(null);
        onOpenChange(next);
      }}
      trigger={
        <button
          type="button"
          aria-label={t("inbox.filter.button")}
          className="ui-button flex size-7 items-center justify-center rounded-full text-fg-tertiary hover:bg-popover-hover hover:text-fg"
        >
          <ListFilter size={15} />
        </button>
      }
    />
  );
}

export function InboxFilterChips({
  value,
  onChange,
}: {
  value: InboxFilter;
  onChange: (next: InboxFilter) => void;
}) {
  const choices = useFilterChoices();
  const chosen = Object.entries(value) as [Dimension, string][];
  if (chosen.length === 0) return null;
  return (
    <ul aria-label={t("inbox.filter.list")} className="flex flex-wrap gap-1 px-3 pt-2">
      {chosen.map(([dimension, id]) => {
        const name = choices[dimension].find((c) => c.id === id)?.label ?? t("filter.unknown");
        return (
          <li
            key={dimension}
            className="flex h-6 items-center gap-1 rounded-md border border-strong pl-2 text-xs text-fg-secondary"
          >
            {t("inbox.filter.chip", { property: DIMENSIONS[dimension], value: name })}
            <IconButton
              label={t("inbox.filter.remove", { property: DIMENSIONS[dimension].toLowerCase() })}
              className="size-6"
              onClick={() => onChange(picked(value, dimension, id))}
            >
              <X size={11} />
            </IconButton>
          </li>
        );
      })}
    </ul>
  );
}
