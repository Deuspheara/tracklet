/** The issues a team files again and again. */

import { Trash2 } from "lucide-react";
import { remove, useRecords, useWrite } from "@/api/records";
import { ConfirmButton } from "@/components/tracklet/form";
import { IconButton } from "@/components/tracklet/icon-button";
import { List, Row, Section } from "@/components/tracklet/page";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { formatDay, today } from "@/lib/dates";
import { cadence, nextOccurrence } from "@/lib/recurrence";
import { ADMIN, mayDelete } from "@/lib/roles";
import { RepeatPreview } from "./repeat-preview";

export function RecurringSection({ teamId, editable }: { teamId: string; editable: boolean }) {
  const rules = useRecords("recurring_issue", { field: "team_id", value: teamId });
  const { send } = useWrite();
  const { directory } = useWorkspace();
  // Who may change a rule may try it: someone in the team, or an admin.
  const mayTry =
    directory.me.role >= ADMIN ||
    directory.teams.find((team) => team.id === teamId)?.member_ids.includes(directory.me.user_id);
  return (
    <Section title={t("more.recurring.title")}>
      <List empty={rules.isPending ? t("common.loading") : t("more.recurring.none")}>
        {(rules.data ?? []).map((rule) => (
          <Row key={rule.id}>
            <div className="mr-auto min-w-0">
              <p className="truncate font-medium text-fg">{rule.title}</p>
              <p className="text-xs text-fg-tertiary">
                {t("more.recurring.next", {
                  cadence: cadence(rule.unit, rule.every),
                  day: formatDay(
                    nextOccurrence(
                      rule.anchor,
                      rule.unit,
                      rule.every,
                      Math.max(rule.last_due, today() - 1),
                    ),
                  ),
                })}
              </p>
            </div>
            {editable && mayDelete(directory.me, rule.creator_id) && (
              <ConfirmButton
                title={t("more.recurring.stopTitle", { title: rule.title })}
                description={t("more.recurring.stopNote")}
                confirm={t("more.recurring.stop")}
                onConfirm={() => send(remove("recurring_issue", rule.id))}
                trigger={(open) => (
                  <IconButton
                    label={t("more.recurring.stopName", { title: rule.title })}
                    onClick={open}
                  >
                    <Trash2 size={14} />
                  </IconButton>
                )}
              />
            )}
            {editable && mayTry && (
              <div className="basis-full">
                <RepeatPreview
                  teamId={teamId}
                  name={t("more.recurring.try.name", { title: rule.title })}
                  values={{
                    title: rule.title,
                    unit: rule.unit,
                    every: rule.every,
                    anchor: rule.anchor,
                    last_due: rule.last_due,
                  }}
                />
              </div>
            )}
          </Row>
        ))}
      </List>
    </Section>
  );
}
