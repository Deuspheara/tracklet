/** The project list's filters, grouping and order. */

import { ListFilter, SlidersHorizontal, X } from "lucide-react";
import { useRecords } from "@/api/records";
import { Select } from "@/components/tracklet/form";
import { PriorityIcon } from "@/components/tracklet/priority-icon";
import { StatusIcon } from "@/components/tracklet/status-icon";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";
import { priorityOptions, toggled, workspaceLabelOptions } from "@/features/issues/pickers/options";
import { type Option, Picker } from "@/features/issues/pickers/picker";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { type Arrangement, DEPENDENCIES, GROUPS, isFiltered, ORDERS } from "./arrange";
import { PROJECT_STATUS, PROJECT_STATUSES } from "./status";

type Filtered = "status" | "priority" | "label" | "dependency";

export const useDependencies = () => useRecords("project_dependency").data ?? [];

export function ArrangeBar({
  value,
  onChange,
}: {
  value: Arrangement;
  onChange: (next: Arrangement) => void;
}) {
  const { directory } = useWorkspace();
  const filters: [Filtered, string, Option[]][] = [
    [
      "status",
      t("field.status"),
      PROJECT_STATUSES.map((id) => ({
        id,
        label: PROJECT_STATUS[id].label,
        icon: <StatusIcon kind={PROJECT_STATUS[id].kind} />,
      })),
    ],
    [
      "priority",
      t("field.priority"),
      priorityOptions.map((o) => ({ ...o, icon: <PriorityIcon priority={Number(o.id)} /> })),
    ],
    ["label", t("field.label"), workspaceLabelOptions(directory)],
    [
      "dependency",
      t("projects.dependency"),
      Object.entries(DEPENDENCIES).map(([id, label]) => ({ id, label })),
    ],
  ];
  const select = "h-7 text-xs";
  return (
    <div className="flex min-h-(--size-filterbar-h) shrink-0 flex-wrap items-center gap-1.5 border-b border-subtle py-1.5 pr-3.5 pl-[22px] max-sm:pl-2">
      <ListFilter size={14} className="text-fg-tertiary" aria-hidden />
      {filters.map(([key, title, options]) => {
        const chosen = value[key] ?? [];
        const names = options.filter((o) => chosen.includes(o.id)).map((o) => o.label);
        return (
          <Picker
            key={key}
            multiple
            label={title}
            placeholder={t("projects.filterBy", { title: title.toLowerCase() })}
            options={options}
            selected={chosen}
            onSelect={(id) => {
              const next = toggled(chosen, id);
              onChange({ ...value, [key]: next.length ? next : undefined });
            }}
            trigger={
              <button
                type="button"
                className={`h-7 max-w-52 truncate rounded-md border px-2 text-xs font-medium ${names.length ? "border-strong bg-control-active text-fg" : "border-subtle text-fg-tertiary hover:text-fg"}`}
              >
                {names.length ? `${title}: ${names.join(", ")}` : title}
              </button>
            }
          />
        );
      })}
      {isFiltered(value) && (
        <button
          type="button"
          className="flex h-7 items-center gap-1 rounded-md px-2 text-xs text-fg-tertiary hover:text-fg"
          onClick={() => onChange({ group: value.group, order: value.order })}
        >
          <X size={12} aria-hidden /> {t("common.clear")}
        </button>
      )}
      <Popover>
        <PopoverTrigger className="ml-auto flex h-7 items-center gap-1.5 rounded-md border border-strong bg-control px-2.5 font-medium text-fg-secondary">
          <SlidersHorizontal size={14} />
          {t("projects.display")}
        </PopoverTrigger>
        <PopoverContent align="end" className="w-64 gap-2.5 p-3">
          <div className="flex items-center justify-between gap-3 text-fg-secondary">
            {t("projects.groupBy")}
            <Select
              aria-label={t("projects.groupBy")}
              className={select}
              value={value.group ?? "status"}
              onChange={(e) =>
                onChange({
                  ...value,
                  group:
                    e.target.value === "status"
                      ? undefined
                      : (e.target.value as Arrangement["group"]),
                })
              }
            >
              {Object.entries(GROUPS).map(([id, label]) => (
                <option key={id} value={id}>
                  {label}
                </option>
              ))}
              <option value="none">{t("projects.noGrouping")}</option>
            </Select>
          </div>
          <div className="flex items-center justify-between gap-3 text-fg-secondary">
            {t("projects.orderBy")}
            <Select
              aria-label={t("projects.orderBy")}
              className={select}
              value={value.order ?? ""}
              onChange={(e) =>
                onChange({
                  ...value,
                  order: (e.target.value || undefined) as Arrangement["order"],
                })
              }
            >
              <option value="">{t("common.name")}</option>
              {Object.entries(ORDERS).map(([id, label]) => (
                <option key={id} value={id}>
                  {label}
                </option>
              ))}
            </Select>
          </div>
        </PopoverContent>
      </Popover>
    </div>
  );
}
