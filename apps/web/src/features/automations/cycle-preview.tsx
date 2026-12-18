/** The cycle rule tried with values that are not saved. Nothing here writes. */

import { useMutation } from "@tanstack/react-query";
import { useState } from "react";
import type { CycleRuleDraft } from "@/api/generated";
import { previewCycleRuleMutation } from "@/api/generated/@tanstack/react-query.gen";
import { useRecords } from "@/api/records";
import { Select } from "@/components/tracklet/form";
import { Button } from "@/components/ui/button";
import { Switch } from "@/components/ui/switch";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { formatDay } from "@/lib/dates";
import { Effect } from "./rule-preview";

/** `INHERIT_CYCLES` in `crates/model`: a sub-team that takes its parent's cycle rule. */
const INHERIT_CYCLES = 8;

const span = (cycle: { starts_on: number; ends_on: number }) => ({
  from: formatDay(cycle.starts_on),
  to: formatDay(cycle.ends_on),
});

export function CyclePreview({
  teamId,
  saved,
  withLength,
  lengths,
  label,
}: {
  teamId: string;
  saved: CycleRuleDraft;
  /** What saving a new length would change besides it. */
  withLength: Partial<CycleRuleDraft>;
  lengths: number[];
  label: (weeks: number) => string;
}) {
  const { id: ws } = useWorkspace();
  const profile = useRecords("team_profile", { field: "team_id", value: teamId });
  const inherited = ((profile.data?.[0]?.inherits ?? 0) & INHERIT_CYCLES) !== 0;
  const [open, setOpen] = useState(false);
  const [typed, setTyped] = useState<Partial<CycleRuleDraft>>({});
  const newLength = typed.cadence_weeks !== undefined;
  const values = { ...saved, ...(newLength ? withLength : {}), ...typed };
  // One call per click, never on typing: the server reads every issue of the workspace.
  const preview = useMutation(previewCycleRuleMutation());
  // An answer is shown only beside the values it was asked for.
  const asked = preview.variables?.body;
  const answer =
    asked &&
    (Object.keys(values) as (keyof CycleRuleDraft)[]).every((key) => asked[key] === values[key])
      ? preview.data
      : undefined;
  const created = t("automations.try.cycles.created", { count: answer?.new_cycles.length ?? 0 });

  return (
    <div className="flex flex-col items-start gap-3">
      <Button
        variant="outline"
        aria-expanded={open}
        onClick={() => {
          preview.reset();
          setOpen(!open);
        }}
      >
        {t("automations.try")}
      </Button>
      {open && (
        <div className="flex w-full flex-col gap-3 rounded-(--radius-card) border border-subtle bg-raised p-4">
          <p className="text-xs text-fg-tertiary">{t("automations.try.cycles.description")}</p>
          {inherited ? (
            <p className="text-fg-secondary">{t("automations.try.cycles.inherited")}</p>
          ) : (
            <>
              <div className="flex flex-wrap items-center justify-between gap-2">
                <span aria-hidden className="text-fg-secondary">
                  {t("automations.try.cycles.length")}
                </span>
                <Select
                  aria-label={t("automations.try.cycles.length")}
                  value={values.cadence_weeks}
                  onChange={(e) => {
                    // As saving the same choice would: a new length also starts the cycles, and
                    // the saved one chosen again changes nothing.
                    const cadence_weeks = +e.target.value;
                    const { cadence_weeks: _, auto_start: __, ...rest } = typed;
                    setTyped(
                      cadence_weeks === saved.cadence_weeks
                        ? rest
                        : { ...rest, cadence_weeks, auto_start: cadence_weeks > 0 },
                    );
                  }}
                >
                  {[...new Set([...lengths, saved.cadence_weeks])]
                    .sort((a, b) => a - b)
                    .map((weeks) => (
                      <option key={weeks} value={weeks}>
                        {label(weeks)}
                      </option>
                    ))}
                </Select>
              </div>
              <div className="flex items-center justify-between gap-2">
                <span aria-hidden className="text-fg-secondary">
                  {t("automations.try.cycles.rollover")}
                </span>
                <Switch
                  aria-label={t("automations.try.cycles.rollover")}
                  checked={values.rollover}
                  onCheckedChange={(rollover) => setTyped({ ...typed, rollover })}
                />
              </div>
            </>
          )}
          <Button
            className="self-start aria-disabled:opacity-40"
            disabled={preview.isPending || !profile.isSuccess}
            focusableWhenDisabled
            onClick={() => preview.mutate({ path: { ws, team: teamId }, body: values })}
          >
            {preview.isPending ? t("common.loading") : t("automations.try.run")}
          </Button>
          <div aria-live="polite" className="flex flex-col gap-3">
            {answer && !answer.mac_will_run && (
              <p className="text-fg">{t("automations.try.cycles.nobody")}</p>
            )}
            {answer?.mac_will_run && (
              <>
                {answer.new_cycles.length + answer.moves.length === 0 && (
                  <p className="text-fg">{t("automations.try.cycles.nothing")}</p>
                )}
                {answer.new_cycles.length > 0 && (
                  <div className="flex flex-col gap-1">
                    <p className="font-medium text-fg">{created}</p>
                    <ul aria-label={created}>
                      {answer.new_cycles.map((cycle) => (
                        <li key={cycle.starts_on} className="px-2 text-fg-secondary">
                          {t("automations.try.cycles.span", span(cycle))}
                        </li>
                      ))}
                    </ul>
                  </div>
                )}
                {answer.moves.map((move) => (
                  <Effect
                    key={move.starts_on}
                    title={t("automations.try.cycles.moved", {
                      count: move.total,
                      ...span(move),
                    })}
                    found={move}
                  />
                ))}
                <p className="text-xs text-fg-tertiary">{t("automations.try.cycles.direct")}</p>
              </>
            )}
          </div>
        </div>
      )}
    </div>
  );
}
