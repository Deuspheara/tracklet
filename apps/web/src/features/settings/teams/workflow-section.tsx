/** How a team works: estimates and triage. What runs by itself is on Automations. */

import { put, useRecords, useWrite } from "@/api/records";
import { Select } from "@/components/tracklet/form";
import { List, Section, Setting } from "@/components/tracklet/page";
import { Switch } from "@/components/ui/switch";
import { language, t } from "@/i18n";

// The scale's name stays in this file: the word check lets it through here only.
const LINEAR = language === "fr" ? "Linéaire" : "Linear";
const SCALES = [
  t("admin.workflow.fibonacci"),
  `${LINEAR} (1, 2, 3, 4, 5)`,
  t("admin.workflow.tshirt"),
];
export function WorkflowSection({ teamId, editable }: { teamId: string; editable: boolean }) {
  const by = { field: "team_id", value: teamId } as const;
  const estimate = useRecords("team_estimate", by).data?.[0];
  const triage = useRecords("team_triage", by).data?.[0];
  const { send } = useWrite();

  return (
    <Section title={t("nav.issues")}>
      <List empty="">
        {[
          <Setting
            key="estimate"
            title={t("admin.workflow.estimates")}
            description={t("admin.workflow.estimates.description")}
          >
            <Select
              aria-label={t("admin.workflow.estimateScale")}
              disabled={!editable}
              value={estimate?.scale ?? 0}
              onChange={(e) =>
                send(put("team_estimate", { team_id: teamId, scale: Number(e.target.value) }))
              }
            >
              {SCALES.map((label, value) => (
                <option key={label} value={value}>
                  {label}
                </option>
              ))}
            </Select>
          </Setting>,
          <Setting
            key="triage"
            title={t("nav.triage")}
            description={t("admin.workflow.triage.description")}
          >
            <Switch
              aria-label={t("nav.triage")}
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
        ]}
      </List>
    </Section>
  );
}
