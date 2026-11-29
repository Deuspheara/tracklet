/** How a team works: estimates, triage, cycles and what closes by itself. */
import { put, useRecords, useWrite } from "@/api/records";
import { Select } from "@/components/tracklet/form";
import { List, Section, Setting } from "@/components/tracklet/page";
import { Switch } from "@/components/ui/switch";

const SCALES = ["Fibonacci (1, 2, 3, 5, 8)", "Linear (1, 2, 3, 4, 5)", "T-shirt sizes"];
const DAYS = [0, 30, 60, 90, 180, 365];
const after = (days: number) => (days === 0 ? "Never" : `After ${days} days`);

export function WorkflowSection({ teamId, editable }: { teamId: string; editable: boolean }) {
  const by = { field: "team_id", value: teamId } as const;
  const estimate = useRecords("team_estimate", by).data?.[0];
  const triage = useRecords("team_triage", by).data?.[0];
  const automation = useRecords("team_automation", by).data?.[0];
  const rule = useRecords("cycle_rule", by).data?.[0];
  const autoAdd = useRecords("cycle_auto_add", by).data?.[0];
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
  const joins = (which: keyof typeof joining, title: string, verb: string) => (
    <Setting
      key={which}
      title={title}
      description={`An issue ${verb} without a cycle joins the current one.`}
    >
      <Switch
        aria-label={title}
        disabled={!editable}
        checked={joining[which]}
        onCheckedChange={(on) =>
          send(put("cycle_auto_add", { team_id: teamId, ...joining, [which]: on }))
        }
      />
    </Setting>
  );
  const choose = (
    label: string,
    value: number,
    options: { value: number; label: string }[],
    onChange: (value: number) => void,
  ) => (
    <Select
      aria-label={label}
      disabled={!editable}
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
      <Section title="Issues">
        <List empty="">
          {[
            <Setting key="estimate" title="Estimates" description="The scale issues are sized on.">
              {choose(
                "Estimate scale",
                estimate?.scale ?? 0,
                SCALES.map((label, value) => ({ value, label })),
                (scale) => send(put("team_estimate", { team_id: teamId, scale })),
              )}
            </Setting>,
            <Setting
              key="triage"
              title="Triage"
              description="New issues from others wait to be accepted."
            >
              <Switch
                aria-label="Triage"
                disabled={!editable}
                checked={triage?.enabled ?? false}
                onCheckedChange={(enabled) =>
                  send(
                    put("team_triage", {
                      team_id: teamId,
                      enabled,
                      require_priority: triage?.require_priority ?? false,
                    }),
                  )
                }
              />
            </Setting>,
            <Setting key="close" title="Close stale issues" description="Issues nobody touches.">
              {choose(
                "Close stale issues",
                closing.close_after_days,
                DAYS.map((value) => ({ value, label: after(value) })),
                (close_after_days) =>
                  send(put("team_automation", { team_id: teamId, ...closing, close_after_days })),
              )}
            </Setting>,
            <Setting key="archive" title="Archive closed issues">
              {choose(
                "Archive closed issues",
                closing.archive_after_days,
                DAYS.map((value) => ({ value, label: after(value) })),
                (archive_after_days) =>
                  send(put("team_automation", { team_id: teamId, ...closing, archive_after_days })),
              )}
            </Setting>,
          ]}
        </List>
      </Section>
      <Section title="Cycles">
        <List empty="">
          {[
            <Setting
              key="length"
              title="Create cycles"
              description="Upcoming cycles are made for you."
            >
              {choose(
                "Cycle length",
                cycles.cadence_weeks,
                [0, 1, 2, 3, 4, 6].map((value) => ({
                  value,
                  label: value === 0 ? "By hand" : `Every ${value} week${value > 1 ? "s" : ""}`,
                })),
                (cadence_weeks) => setCycles({ cadence_weeks, auto_start: cadence_weeks > 0 }),
              )}
            </Setting>,
            <Setting
              key="roll"
              title="Roll over"
              description="Unfinished issues move to the next cycle."
            >
              <Switch
                aria-label="Roll unfinished issues over"
                disabled={!editable}
                checked={cycles.rollover}
                onCheckedChange={(rollover) => setCycles({ rollover })}
              />
            </Setting>,
            joins("started", "Add started issues", "started"),
            joins("completed", "Add completed issues", "completed"),
          ]}
        </List>
      </Section>
    </>
  );
}
