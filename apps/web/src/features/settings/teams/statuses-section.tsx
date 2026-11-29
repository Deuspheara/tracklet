/** The workflow of a team: its statuses, grouped by what they mean. */
import { Plus, Trash2 } from "lucide-react";
import { insert, remove, update, useRecords, useWrite } from "@/api/records";
import { ColorPicker } from "@/components/tracklet/color-picker";
import { EditableText } from "@/components/tracklet/form";
import { IconButton } from "@/components/tracklet/icon-button";
import { List, Row, Section } from "@/components/tracklet/page";
import { StatusIcon } from "@/components/tracklet/status-icon";

const KINDS = ["Backlog", "Todo", "Started", "Completed", "Canceled"];
const KIND_COLORS = ["#8b8fa3", "#c7c9d6", "#f2c94c", "#4cb782", "#95a2b3"];

export function StatusesSection({ teamId, editable }: { teamId: string; editable: boolean }) {
  const states = useRecords("workflow_state", { field: "team_id", value: teamId });
  const { send } = useWrite();
  const rows = states.data ?? [];
  return (
    <Section
      title="Statuses"
      description="An issue moves through these. A status that issues use cannot be deleted."
    >
      <div className="flex flex-col gap-4">
        {KINDS.map((title, kind) => {
          const mine = rows
            .filter((s) => s.kind === kind)
            .sort((a, b) => (a.position < b.position ? -1 : 1));
          return (
            <div key={title} className="flex flex-col gap-1.5">
              <div className="flex items-center justify-between">
                <h4 className="text-xs font-medium text-fg-tertiary">{title}</h4>
                {editable && (
                  <IconButton
                    label={`Add a ${title.toLowerCase()} status`}
                    onClick={() =>
                      send(
                        insert("workflow_state", {
                          team_id: teamId,
                          kind,
                          name: `New ${title.toLowerCase()} status`,
                          color: KIND_COLORS[kind] as string,
                        }),
                      )
                    }
                  >
                    <Plus size={14} />
                  </IconButton>
                )}
              </div>
              <List empty="None">
                {mine.map((state) => (
                  <Row key={state.id}>
                    <StatusIcon kind={kind} />
                    <EditableText
                      aria-label={`Name of ${state.name}`}
                      className="flex-1 border-transparent"
                      disabled={!editable}
                      value={state.name}
                      onSave={(name) => send(update("workflow_state", state.id, { name }))}
                    />
                    {editable && (
                      <>
                        <ColorPicker
                          label={`Colour of ${state.name}`}
                          value={state.color}
                          onChange={(color) => send(update("workflow_state", state.id, { color }))}
                        />
                        <IconButton
                          label={`Delete ${state.name}`}
                          disabled={mine.length === 1}
                          onClick={() => send(remove("workflow_state", state.id))}
                        >
                          <Trash2 size={14} />
                        </IconButton>
                      </>
                    )}
                  </Row>
                ))}
              </List>
            </div>
          );
        })}
      </div>
    </Section>
  );
}
