/** When a new issue is due, how big it is and whether it comes back. */

import { CalendarDays, Repeat, Target } from "lucide-react";
import type { UseFormReturn } from "react-hook-form";
import { useRecords } from "@/api/records";
import { Select, TextInput } from "@/components/tracklet/form";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";
import { RepeatPreview } from "@/features/recurring/repeat-preview";
import { t } from "@/i18n";
import { dayToInput, formatDay, inputToDay } from "@/lib/dates";
import { estimateChoices, estimateLabel, FIBONACCI } from "@/lib/estimates";
import { cadence, UNITS } from "@/lib/recurrence";
import { Chip } from "./chip";
import { type NewIssueForm, useValues } from "./form";

const BY_THE = ["new.byDay", "new.byWeek", "new.byMonth", "new.byYear"] as const;
const UNIT_COUNT = ["new.days", "new.weeks", "new.months", "new.years"] as const;

export function ScheduleChips({ form }: { form: UseFormReturn<NewIssueForm> }) {
  const { teamId, title, estimate, dueOn, repeat } = useValues(form);
  const settings = useRecords("team_estimate", { field: "team_id", value: teamId });
  const scale = settings.data?.[0]?.scale ?? FIBONACCI;
  // The series starts on the due date; with none, the server takes its own day, counted in UTC.
  const first = dueOn ?? Math.floor(Date.now() / 86_400_000);

  return (
    <>
      <Popover>
        <PopoverTrigger
          render={
            <Chip aria-label={t("issue.estimate")} icon={<Target size={14} />}>
              {estimate === null ? null : estimateLabel(estimate, scale)}
            </Chip>
          }
        />
        <PopoverContent align="start" className="w-44 p-2">
          <Select
            aria-label={t("new.points")}
            value={estimate ?? ""}
            onChange={(e) =>
              form.setValue("estimate", e.target.value ? Number(e.target.value) : null)
            }
          >
            <option value="">{t("pick.noEstimate")}</option>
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
            <Chip aria-label={t("issue.dueDate")} icon={<CalendarDays size={14} />}>
              {dueOn === null ? null : formatDay(dueOn)}
            </Chip>
          }
        />
        <PopoverContent align="start" className="w-52 p-2">
          <TextInput
            type="date"
            aria-label={t("new.dueOn")}
            value={dueOn === null ? "" : dayToInput(dueOn)}
            onChange={(e) => form.setValue("dueOn", inputToDay(e.target.value))}
          />
        </PopoverContent>
      </Popover>
      <Popover>
        <PopoverTrigger
          render={
            <Chip aria-label={t("new.repeat")} icon={<Repeat size={14} />}>
              {repeat ? cadence(repeat.unit, repeat.every) : null}
            </Chip>
          }
        />
        <PopoverContent
          align="start"
          // The preview makes it tall: on a short screen it scrolls rather than leave it.
          className="max-h-(--available-height) w-64 gap-2 overflow-y-auto p-2"
        >
          <Select
            aria-label={t("new.repeats")}
            value={repeat?.unit ?? ""}
            onChange={(e) =>
              form.setValue(
                "repeat",
                e.target.value ? { unit: Number(e.target.value), every: repeat?.every ?? 1 } : null,
              )
            }
          >
            <option value="">{t("new.noRepeat")}</option>
            {UNITS.map((unit, i) => (
              <option key={unit} value={i}>
                {t(BY_THE[i] ?? "new.byDay")}
              </option>
            ))}
          </Select>
          {repeat && (
            <div className="flex items-center gap-2 text-fg-secondary">
              {t("new.every")}
              <TextInput
                aria-label={t("new.every")}
                type="number"
                min={1}
                max={365}
                className="w-20"
                value={repeat.every}
                onChange={(e) =>
                  form.setValue("repeat", {
                    ...repeat,
                    every: Math.min(365, Math.max(1, Math.trunc(Number(e.target.value)) || 1)),
                  })
                }
              />
              {t(UNIT_COUNT[repeat.unit] ?? "new.days", { count: repeat.every })}
            </div>
          )}
          {repeat && (
            <RepeatPreview
              teamId={teamId}
              values={{
                title: title.trim(),
                unit: repeat.unit,
                every: repeat.every,
                anchor: first,
                last_due: first,
              }}
            />
          )}
        </PopoverContent>
      </Popover>
    </>
  );
}
