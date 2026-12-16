/** The properties that are typed in or picked from a scale rather than from the directory. */

import { CalendarDays, Target } from "lucide-react";
import { useRecords } from "@/api/records";
import { DateInput } from "@/components/tracklet/date-input";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";
import { t } from "@/i18n";
import { formatDay } from "@/lib/dates";
import { estimateChoices, estimateLabel, estimateShort, FIBONACCI } from "@/lib/estimates";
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
          <Value
            aria-label={t("issue.estimate")}
            empty={value === null}
            icon={<Target size={15} />}
          >
            {value === null ? t("issue.setEstimate") : estimateLabel(value, scale)}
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
            className="h-7 min-w-9 rounded-full border border-subtle px-2 text-fg-secondary hover:bg-popover-hover aria-pressed:border-brand aria-pressed:bg-brand-soft"
          >
            {choice === null ? t("issue.noneOption") : estimateShort(choice, scale)}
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
          <Value
            aria-label={t("issue.dueDate")}
            empty={value === null}
            icon={
              <CalendarDays
                size={15}
                className={
                  value !== null && value * 86_400_000 < Date.now() - 86_400_000
                    ? "text-danger"
                    : undefined
                }
              />
            }
          >
            {value !== null ? formatDay(value) : t("issue.setDueDate")}
          </Value>
        }
      />
      <PopoverContent align="start" className="w-52">
        <DateInput aria-label={t("issue.dueDate")} value={value} onSave={onChange} />
        {value !== null && (
          <button
            type="button"
            className="self-start text-fg-tertiary hover:text-fg"
            onClick={() => onChange(null)}
          >
            {t("issue.removeDueDate")}
          </button>
        )}
      </PopoverContent>
    </Popover>
  );
}
