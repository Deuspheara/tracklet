/** The properties that are typed in or picked from a scale rather than from the directory. */
import { CalendarDays, Target } from "lucide-react";
import { useRecords } from "@/api/records";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";
import { dayToInput, formatDay, inputToDay } from "@/lib/dates";
import { estimateChoices, estimateLabel, FIBONACCI } from "@/lib/estimates";
import { Value } from "./property-row";

export function EstimateProperty({
  teamId,
  value,
  onChange,
}: {
  teamId: string;
  value: number | null;
  onChange: (value: number | null) => void;
}) {
  const settings = useRecords("team_estimate", { field: "team_id", value: teamId });
  const scale = settings.data?.[0]?.scale ?? FIBONACCI;
  return (
    <Popover>
      <PopoverTrigger
        render={
          <Value aria-label="Estimate" empty={value === null} icon={<Target size={15} />}>
            {value === null ? "Set estimate" : estimateLabel(value, scale)}
          </Value>
        }
      />
      <PopoverContent align="start" className="w-52 flex-row flex-wrap gap-1 p-2">
        {[null, ...estimateChoices(scale)].map((choice) => (
          <button
            key={String(choice)}
            type="button"
            aria-pressed={choice === value}
            onClick={() => onChange(choice)}
            className="h-7 min-w-9 rounded-md border border-subtle px-2 text-fg-secondary hover:bg-popover-hover aria-pressed:border-brand aria-pressed:bg-brand-soft"
          >
            {choice === null ? "None" : estimateLabel(choice, scale).replace(/ points?$/, "")}
          </button>
        ))}
      </PopoverContent>
    </Popover>
  );
}

/** `value` is a day number. */
export function DueDateProperty({
  value,
  onChange,
}: {
  value: number | null;
  onChange: (day: number | null) => void;
}) {
  return (
    <Popover>
      <PopoverTrigger
        render={
          <Value aria-label="Due date" empty={value === null} icon={<CalendarDays size={15} />}>
            {value !== null ? formatDay(value) : "Set due date"}
          </Value>
        }
      />
      <PopoverContent align="start" className="w-52">
        <input
          type="date"
          aria-label="Due date"
          className="h-8 rounded-md border border-strong bg-transparent px-2 text-fg"
          value={value !== null ? dayToInput(value) : ""}
          onChange={(e) => onChange(inputToDay(e.target.value))}
        />
        {value !== null && (
          <button
            type="button"
            className="self-start text-fg-tertiary hover:text-fg"
            onClick={() => onChange(null)}
          >
            Remove due date
          </button>
        )}
      </PopoverContent>
    </Popover>
  );
}
