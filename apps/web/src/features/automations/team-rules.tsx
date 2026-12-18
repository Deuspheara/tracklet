/** What a team's issues and cycles do by themselves, one "when… then…" line each. */

import { put, useRecords, useWrite } from "@/api/records";
import { Select } from "@/components/tracklet/form";
import { List, Section, Setting } from "@/components/tracklet/page";
import { Switch } from "@/components/ui/switch";
import { t } from "@/i18n";
import { CyclePreview } from "./cycle-preview";
import { RulePreview } from "./rule-preview";

const DAYS = [0, 30, 60, 90, 180, 365];
const WEEKS = [0, 1, 2, 3, 4, 6];
/** `INHERIT_CYCLES` in `crates/model`: a sub-team that takes its parent's cycle rule. */
const INHERIT_CYCLES = 8;
const every = (weeks: number) =>
  weeks === 0 ? t("admin.workflow.byHand") : t("admin.workflow.everyWeeks", { count: weeks });
const after = (days: number) =>
  days === 0 ? t("admin.workflow.never") : t("admin.workflow.afterDays", { count: days });

export function TeamRules({ teamId, editable }: { teamId: string; editable: boolean }) {
  const by = { field: "team_id", value: teamId } as const;
  const automations = useRecords("team_automation", by);
  const rules = useRecords("cycle_rule", by);
  const autoAdds = useRecords("cycle_auto_add", by);
  const profile = useRecords("team_profile", by);
  const inherits = ((profile.data?.[0]?.inherits ?? 0) & INHERIT_CYCLES) !== 0;
  const automation = automations.data?.[0];
  const rule = rules.data?.[0];
  const autoAdd = autoAdds.data?.[0];
  // A write sends the whole record: nothing is changed before the stored one has been read.
  const open = {
    closing: editable && automations.isSuccess,
    cycles: editable && rules.isSuccess,
    joining: editable && autoAdds.isSuccess,
  };
  const { send } = useWrite();

  const closing = {
    close_after_days: automation?.close_after_days ?? 0,
    archive_after_days: automation?.archive_after_days ?? 0,
  };
  const cycles = {
    cadence_weeks: rule?.cadence_weeks ?? 0,
    auto_start: rule?.auto_start ?? false,
    cooldown_days: rule?.cooldown_days ?? 0,
    rollover: rule?.rollover ?? true,
  };
  const setCycles = (next: Partial<typeof cycles>) =>
    send(put("cycle_rule", { team_id: teamId, ...cycles, ...next }));
  const joining = { started: autoAdd?.started ?? false, completed: autoAdd?.completed ?? false };
  const joins = (which: keyof typeof joining, title: string) => (
    <Setting key={which} title={title}>
      <Switch
        aria-label={title}
        disabled={!open.joining}
        checked={joining[which]}
        onCheckedChange={(on) =>
          send(put("cycle_auto_add", { team_id: teamId, ...joining, [which]: on }))
        }
      />
    </Setting>
  );
  const choose = (
    label: string,
    enabled: boolean,
    value: number,
    options: { value: number; label: string }[],
    onChange: (value: number) => void,
  ) => (
    <Select
      aria-label={label}
      disabled={!enabled}
      value={value}
      onChange={(e) => onChange(Number(e.target.value))}
    >
      {options.map((o) => (
        <option key={o.value} value={o.value}>
          {o.label}
        </option>
      ))}
    </Select>
  );

  return (
    <>
      <Section title={t("nav.issues")}>
        <List empty="">
          {[
            <Setting key="close" title={t("automations.close")}>
              {choose(
                t("automations.close"),
                open.closing,
                closing.close_after_days,
                DAYS.map((value) => ({ value, label: after(value) })),
                (close_after_days) =>
                  send(put("team_automation", { team_id: teamId, ...closing, close_after_days })),
              )}
            </Setting>,
            <Setting key="archive" title={t("automations.archive")}>
              {choose(
                t("automations.archive"),
                open.closing,
                closing.archive_after_days,
                DAYS.map((value) => ({ value, label: after(value) })),
                (archive_after_days) =>
                  send(put("team_automation", { team_id: teamId, ...closing, archive_after_days })),
              )}
            </Setting>,
          ]}
        </List>
        {open.closing && <RulePreview teamId={teamId} saved={closing} days={DAYS} label={after} />}
      </Section>
      <Section title={t("nav.cycles")}>
        <List empty="">
          {[
            <Setting key="length" title={t("automations.createCycles")}>
              {choose(
                t("automations.createCycles"),
                open.cycles,
                cycles.cadence_weeks,
                WEEKS.map((value) => ({ value, label: every(value) })),
                (cadence_weeks) => setCycles({ cadence_weeks, auto_start: cadence_weeks > 0 }),
              )}
            </Setting>,
            <Setting key="roll" title={t("automations.rollover")}>
              {/* A sub-team's own value is ignored while it follows its parent. */}
              {inherits ? (
                <span className="text-fg-secondary">{t("automations.overview.parent")}</span>
              ) : (
                <Switch
                  aria-label={t("automations.rollover")}
                  disabled={!open.cycles || !profile.isSuccess}
                  // Nothing moves before a rule is saved, though saving one turns it on.
                  checked={rule?.rollover ?? false}
                  onCheckedChange={(rollover) => setCycles({ rollover })}
                />
              )}
            </Setting>,
            joins("started", t("automations.addStarted")),
            joins("completed", t("automations.addCompleted")),
          ]}
        </List>
        {open.cycles && (
          <CyclePreview
            teamId={teamId}
            // What the page shows; a first save also turns the moves on.
            saved={{ ...cycles, rollover: rule?.rollover ?? false }}
            withLength={rule ? {} : { rollover: cycles.rollover }}
            lengths={WEEKS}
            label={every}
          />
        )}
      </Section>
    </>
  );
}
