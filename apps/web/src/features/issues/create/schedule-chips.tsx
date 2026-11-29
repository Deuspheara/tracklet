/** When a new issue is due, how big it is and whether it comes back. */
import { CalendarDays, Repeat, Target } from "lucide-react";
import type { UseFormReturn } from "react-hook-form";
import { useRecords } from "@/api/records";
import { Select, TextInput } from "@/components/tracklet/form";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";
import { dayToInput, formatDay, inputToDay } from "@/lib/dates";
import { estimateChoices, estimateLabel, FIBONACCI } from "@/lib/estimates";
import { cadence, UNITS } from "@/lib/recurrence";
import { Chip } from "./chip";
import { type NewIssueForm, useValues } from "./form";

export function ScheduleChips({ form }: { form: UseFormReturn<NewIssueForm> }) {
  const { teamId, estimate, dueOn, repeat } = useValues(form);
  const settings = useRecords("team_estimate", { field: "team_id", value: teamId });
  const scale = settings.data?.[0]?.scale ?? FIBONACCI;

  return (
    <>
      <Popover>
        <PopoverTrigger
          render={
            <Chip aria-label="Estimate" icon={<Target size={14} />}>
              {estimate === null ? null : estimateLabel(estimate, scale)}
            </Chip>
          }
        />
        <PopoverContent align="start" className="w-44 p-2">
          <Select
            aria-label="Points"
            value={estimate ?? ""}
            onChange={(e) =>
              form.setValue("estimate", e.target.value ? Number(e.target.value) : null)
            }
          >
            <option value="">No estimate</option>
            {estimateChoices(scale).map((n) => (
              <option key={n} value={n}>
                {estimateLabel(n, scale)}
              </option>
            ))}
          </Select>
        </PopoverContent>
      </Popover>
      <Popover>
        <PopoverTrigger
          render={
            <Chip aria-label="Due date" icon={<CalendarDays size={14} />}>
              {dueOn === null ? null : formatDay(dueOn)}
            </Chip>
          }
        />
        <PopoverContent align="start" className="w-52 p-2">
          <TextInput
            type="date"
            aria-label="Due on"
            value={dueOn === null ? "" : dayToInput(dueOn)}
            onChange={(e) => form.setValue("dueOn", inputToDay(e.target.value))}
          />
        </PopoverContent>
      </Popover>
      <Popover>
        <PopoverTrigger
          render={
            <Chip aria-label="Repeat" icon={<Repeat size={14} />}>
              {repeat ? cadence(repeat.unit, repeat.every) : null}
            </Chip>
          }
        />
        <PopoverContent align="start" className="w-64 gap-2 p-2">
          <Select
            aria-label="Repeats"
            value={repeat?.unit ?? ""}
            onChange={(e) =>
              form.setValue(
                "repeat",
                e.target.value ? { unit: Number(e.target.value), every: repeat?.every ?? 1 } : null,
              )
            }
          >
            <option value="">Does not repeat</option>
            {UNITS.map((unit, i) => (
              <option key={unit} value={i}>
                By the {unit}
              </option>
            ))}
          </Select>
          {repeat && (
            <div className="flex items-center gap-2 text-fg-secondary">
              Every
              <TextInput
                aria-label="Every"
                type="number"
                min={1}
                max={365}
                className="w-20"
                value={repeat.every}
                onChange={(e) =>
                  form.setValue("repeat", {
                    ...repeat,
                    every: Math.min(365, Math.max(1, Number(e.target.value) || 1)),
                  })
                }
              />
              {UNITS[repeat.unit]}
              {repeat.every > 1 ? "s" : ""}
            </div>
          )}
        </PopoverContent>
      </Popover>
    </>
  );
}
