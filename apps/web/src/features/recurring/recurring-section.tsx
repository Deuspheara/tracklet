/** The issues a team files again and again. */
import { Trash2 } from "lucide-react";
import { remove, useRecords, useWrite } from "@/api/records";
import { ConfirmButton } from "@/components/tracklet/form";
import { IconButton } from "@/components/tracklet/icon-button";
import { List, Row, Section } from "@/components/tracklet/page";
import { formatDay, today } from "@/lib/dates";
import { cadence, nextOccurrence } from "@/lib/recurrence";

export function RecurringSection({ teamId, editable }: { teamId: string; editable: boolean }) {
  const rules = useRecords("recurring_issue", { field: "team_id", value: teamId });
  const { send } = useWrite();
  return (
    <Section title="Recurring issues">
      <List
        empty={
          rules.isPending
            ? "Loading..."
            : 'None. Set "Repeat" on a new issue to file it again by itself.'
        }
      >
        {(rules.data ?? []).map((rule) => (
          <Row key={rule.id}>
            <div className="mr-auto min-w-0">
              <p className="truncate font-medium text-fg">{rule.title}</p>
              <p className="text-xs text-fg-tertiary">
                {cadence(rule.unit, rule.every)} · next{" "}
                {formatDay(
                  nextOccurrence(
                    rule.anchor,
                    rule.unit,
                    rule.every,
                    Math.max(rule.last_due, today() - 1),
                  ),
                )}
              </p>
            </div>
            {editable && (
              <ConfirmButton
                title={`Stop repeating “${rule.title}”?`}
                description="Issues already filed stay."
                confirm="Stop repeating"
                onConfirm={() => send(remove("recurring_issue", rule.id))}
                trigger={(open) => (
                  <IconButton label={`Stop repeating ${rule.title}`} onClick={open}>
                    <Trash2 size={14} />
                  </IconButton>
                )}
              />
            )}
          </Row>
        ))}
      </List>
    </Section>
  );
}
