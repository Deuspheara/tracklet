/** "Display": grouping, ordering, which issues and which properties a list shows. */
import { ArrowDownUp, SlidersHorizontal } from "lucide-react";
import { useRef } from "react";
import { put, useWrite } from "@/api/records";
import { Select } from "@/components/tracklet/form";
import { IconButton } from "@/components/tracklet/icon-button";
import { Button } from "@/components/ui/button";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";
import { Switch } from "@/components/ui/switch";
import { useWorkspace } from "@/features/workspace/context";
import { ViewToggle } from "../view-toggle";
import {
  COMPLETED,
  COMPLETED_NAMES,
  type Display,
  GROUPING_NAMES,
  GROUPINGS,
  ORDERING_NAMES,
  ORDERINGS,
  PROP_NAMES,
} from "./model";
import { useListDisplay } from "./use-display";

/** A round button of a list's bar. */
export const TOOL =
  "flex size-7 items-center justify-center rounded-full text-fg-tertiary hover:bg-row-hover hover:text-fg aria-expanded:bg-control-active aria-expanded:text-fg aria-pressed:bg-control-active aria-pressed:text-fg";

const SWITCHES = [
  ["show_sub_issues", "Show sub-issues"],
  ["nested", "Nest sub-issues"],
  ["show_empty_groups", "Show empty groups"],
  ["completed_recency", "Order completed by recency"],
] as const;

export function DisplayPopover({
  teamId,
  open,
  onOpenChange,
}: {
  teamId?: string;
  open: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  const { display, change, reset } = useListDisplay(teamId);
  const { directory } = useWorkspace();
  const { send } = useWrite();
  const choose = <K extends keyof Display>(
    label: string,
    field: K,
    values: readonly Display[K][],
    names: Record<string, string>,
  ) => (
    <div className="flex items-center justify-between gap-3">
      <span className="text-fg-secondary">{label}</span>
      <Select
        aria-label={label}
        className="h-7 w-40"
        value={String(display[field])}
        onChange={(e) => change({ [field]: e.target.value } as Partial<Display>)}
      >
        {values.map((v) => (
          <option key={String(v)} value={String(v)}>
            {names[String(v)]}
          </option>
        ))}
      </Select>
    </div>
  );

  // Closing returns the focus to the button only if the button opened it: after a key, the
  // keys go back to the list.
  const byTrigger = useRef(false);

  return (
    <Popover
      open={open}
      onOpenChange={(next) => {
        if (next) byTrigger.current = true;
        onOpenChange(next);
      }}
    >
      <PopoverTrigger aria-label="Display" title="Display options (V)" className={TOOL}>
        <SlidersHorizontal size={15} />
      </PopoverTrigger>
      <PopoverContent
        align="end"
        className="w-80 gap-2.5 p-3"
        finalFocus={() => {
          const back = byTrigger.current;
          byTrigger.current = false;
          return back;
        }}
      >
        <ViewToggle teamId={teamId} />
        {choose("Grouping", "grouping", GROUPINGS, GROUPING_NAMES)}
        {choose("Sub-grouping", "sub_grouping", GROUPINGS, GROUPING_NAMES)}
        <div className="flex items-end gap-1">
          <div className="flex-1">{choose("Ordering", "ordering", ORDERINGS, ORDERING_NAMES)}</div>
          <IconButton
            label="Reverse the order"
            aria-pressed={display.descending}
            className="aria-pressed:bg-control-active"
            onClick={() => change({ descending: !display.descending })}
          >
            <ArrowDownUp size={14} />
          </IconButton>
        </div>
        {choose("Completed issues", "completed", COMPLETED, COMPLETED_NAMES)}
        {SWITCHES.map(([field, label]) => (
          <div key={field} className="flex items-center justify-between">
            <span className="text-fg-secondary">{label}</span>
            <Switch
              aria-label={label}
              checked={display[field]}
              onCheckedChange={(on) => change({ [field]: on })}
            />
          </div>
        ))}
        <fieldset className="flex flex-wrap gap-1 border-t border-subtle pt-2.5">
          <legend className="sr-only">Properties shown</legend>
          {PROP_NAMES.map(([prop, label]) => (
            <button
              key={prop}
              type="button"
              aria-pressed={display.props[prop]}
              onClick={() => change({ props: { ...display.props, [prop]: !display.props[prop] } })}
              className="rounded-full border border-subtle px-2.5 py-0.5 text-xs text-fg-tertiary aria-pressed:border-strong aria-pressed:bg-control-active aria-pressed:text-fg"
            >
              {label}
            </button>
          ))}
        </fieldset>
        <div className="flex justify-between border-t border-subtle pt-2.5">
          <Button size="sm" variant="ghost" onClick={reset}>
            Reset
          </Button>
          {teamId && directory.me.role >= 2 && (
            <Button
              size="sm"
              variant="outline"
              onClick={() =>
                send(put("team_display", { team_id: teamId, display: JSON.stringify(display) }))
              }
            >
              Save as team default
            </Button>
          )}
        </div>
      </PopoverContent>
    </Popover>
  );
}
