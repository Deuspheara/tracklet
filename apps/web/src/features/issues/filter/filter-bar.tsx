/** The conditions of a list as chips: each field, operator and values, and groups of them. */
import { ListFilter, Plus, X } from "lucide-react";
import { useRecords } from "@/api/records";
import { IconButton } from "@/components/tracklet/icon-button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { useWorkspace } from "@/features/workspace/context";
import { AddFilter } from "./add-filter";
import { choicesOf, FIELDS, opLabel, opsOf, type Source, valueLabel } from "./fields";
import {
  addGroup,
  type Clause,
  emptyFilter,
  type Filter,
  GROUP_DEPTH,
  removeGroup,
  setClause,
  toggleValue,
} from "./model";
import { ValuePicker } from "./value-picker";

const PART = "flex h-full items-center gap-1.5 px-2 hover:bg-popover-hover";
const TEXT = "flex h-6 items-center rounded-md px-1.5 text-xs text-fg-tertiary hover:text-fg";

export function FilterBar({
  filter,
  teamId,
  onChange,
  asked,
}: {
  filter: Filter;
  teamId?: string;
  onChange: (filter: Filter) => void;
  /** Opens the "Filter" menu from outside. */
  asked?: { open: boolean; close: () => void };
}) {
  const { directory } = useWorkspace();
  const milestones = useRecords("milestone");
  const source = { directory, teamId, milestones: milestones.data ?? [] };
  return <Group group={filter} depth={0} source={source} onChange={onChange} asked={asked} />;
}

function Group({
  group,
  depth,
  source,
  onChange,
  asked,
}: {
  group: Filter;
  depth: number;
  source: Source;
  onChange: (group: Filter) => void;
  asked?: { open: boolean; close: () => void };
}) {
  const conditions = group.clauses.length + group.groups.length;
  const root = depth === 0;
  const add = (
    <AddFilter
      asked={asked}
      group={group}
      source={source}
      onChange={onChange}
      onAddGroup={depth < GROUP_DEPTH ? () => onChange(addGroup(group)) : undefined}
      trigger={
        root ? (
          <button
            type="button"
            className="flex h-7 items-center gap-1.5 rounded-md px-2.5 font-medium text-fg-secondary hover:bg-popover-hover"
          >
            <ListFilter size={14} />
            Filter
          </button>
        ) : (
          <IconButton label="Add to the group">
            <Plus size={13} />
          </IconButton>
        )
      }
    />
  );
  return (
    <>
      {root && add}
      {group.clauses.map((clause, index) => (
        <Chip
          // A group has one chip per field and operator, in the order they were added.
          // biome-ignore lint/suspicious/noArrayIndexKey: see above
          key={`${clause.f}:${index}`}
          clause={clause}
          source={source}
          onChange={(next) => onChange(setClause(group, index, next))}
          onToggle={(value) => onChange(toggleValue(group, clause.f, value))}
        />
      ))}
      {group.groups.map((inner, index) => (
        <fieldset
          // Groups have no names of their own; their place is what tells them apart.
          // biome-ignore lint/suspicious/noArrayIndexKey: see above
          key={index}
          className="flex flex-wrap items-center gap-1.5 rounded-lg border border-dashed border-strong px-1.5 py-0.5"
        >
          <legend className="sr-only">Group of conditions</legend>
          <Group
            group={inner}
            depth={depth + 1}
            source={source}
            onChange={(next) =>
              onChange({ ...group, groups: group.groups.map((g, i) => (i === index ? next : g)) })
            }
          />
          <IconButton label="Remove the group" onClick={() => onChange(removeGroup(group, index))}>
            <X size={13} />
          </IconButton>
        </fieldset>
      ))}
      {conditions > 1 && (
        <button
          type="button"
          className={TEXT}
          onClick={() => onChange({ ...group, any: !group.any })}
        >
          {group.any ? "Match any" : "Match all"}
        </button>
      )}
      {!root && add}
      {root && conditions > 0 && (
        <button type="button" className={TEXT} onClick={() => onChange(emptyFilter())}>
          Clear
        </button>
      )}
    </>
  );
}

function Chip({
  clause,
  source,
  onChange,
  onToggle,
}: {
  clause: Clause;
  source: Source;
  onChange: (clause: Clause | null) => void;
  onToggle: (value: Clause["v"][number]) => void;
}) {
  const choices = choicesOf(clause.f, source);
  const { label, icon: Icon } = FIELDS[clause.f];
  const many = clause.v.length > 1;
  const chosen = clause.v.map((v) => valueLabel(v, choices));
  const shown = chosen.length > 2 ? `${chosen.length} values` : chosen.join(", ");
  return (
    <fieldset className="flex h-6 items-center overflow-hidden rounded-full border border-subtle text-xs text-fg-secondary">
      <legend className="sr-only">{`${label} filter`}</legend>
      <span className="flex items-center gap-1.5 pr-2 pl-2.5">
        <Icon size={12} aria-hidden />
        {label}
      </span>
      <DropdownMenu>
        <DropdownMenuTrigger className={`${PART} text-fg-tertiary`}>
          {opLabel(clause.f, clause.o, many)}
        </DropdownMenuTrigger>
        <DropdownMenuContent className="w-40">
          {opsOf(clause.f).map((op) => (
            <DropdownMenuItem key={op} onClick={() => onChange({ ...clause, o: op })}>
              {opLabel(clause.f, op, many)}
            </DropdownMenuItem>
          ))}
        </DropdownMenuContent>
      </DropdownMenu>
      <ValuePicker
        field={clause.f}
        choices={choices}
        chosen={clause.v}
        onToggle={onToggle}
        trigger={
          <button type="button" className={`${PART} max-w-52 text-fg`}>
            <span className="truncate">{shown}</span>
          </button>
        }
      />
      <button
        type="button"
        aria-label={`Remove the ${label.toLowerCase()} filter`}
        onClick={() => onChange(null)}
        className={`${PART} pr-2`}
      >
        <X size={12} />
      </button>
    </fieldset>
  );
}
