/** The workflow of a team: its statuses, grouped by what they mean. */

import { Plus, Trash2 } from "lucide-react";
import { insert, remove, update, useRecords, useWrite } from "@/api/records";
import { ColorPicker } from "@/components/tracklet/color-picker";
import { EditableText } from "@/components/tracklet/form";
import { IconButton } from "@/components/tracklet/icon-button";
import { List, Row, Section } from "@/components/tracklet/page";
import { StatusIcon } from "@/components/tracklet/status-icon";
import { t } from "@/i18n";

/** By kind: the group's title, its add button, and the name a new status is given. */
const KINDS = [
  {
    id: "backlog",
    title: t("admin.statuses.backlog"),
    add: t("admin.statuses.backlog.add"),
    fresh: t("admin.statuses.backlog.new"),
  },
  {
    id: "todo",
    title: t("admin.statuses.todo"),
    add: t("admin.statuses.todo.add"),
    fresh: t("admin.statuses.todo.new"),
  },
  {
    id: "started",
    title: t("admin.statuses.started"),
    add: t("admin.statuses.started.add"),
    fresh: t("admin.statuses.started.new"),
  },
  {
    id: "completed",
    title: t("admin.statuses.completed"),
    add: t("admin.statuses.completed.add"),
    fresh: t("admin.statuses.completed.new"),
  },
  {
    id: "canceled",
    title: t("admin.statuses.canceled"),
    add: t("admin.statuses.canceled.add"),
    fresh: t("admin.statuses.canceled.new"),
  },
];
const KIND_COLORS = ["#8b8fa3", "#c7c9d6", "#f2c94c", "#4cb782", "#95a2b3"];

export function StatusesSection({ teamId, editable }: { teamId: string; editable: boolean }) {
  const states = useRecords("workflow_state", { field: "team_id", value: teamId });
  const { send } = useWrite();
  const rows = states.data ?? [];
  return (
    <Section title={t("admin.statuses.title")} description={t("admin.statuses.description")}>
      <div className="flex flex-col gap-4">
        {KINDS.map(({ id, title, add, fresh }, kind) => {
          const mine = rows
            .filter((s) => s.kind === kind)
            .sort((a, b) => (a.position < b.position ? -1 : 1));
          return (
            <div key={id} className="flex flex-col gap-1.5">
              <div className="flex items-center justify-between">
                <h4 className="text-xs font-medium text-fg-tertiary">{title}</h4>
                {editable && (
                  <IconButton
                    label={add}
                    onClick={() =>
                      send(
                        insert("workflow_state", {
                          team_id: teamId,
                          kind,
                          name: fresh,
                          color: KIND_COLORS[kind] as string,
                        }),
                      )
                    }
                  >
                    <Plus size={14} />
                  </IconButton>
                )}
              </div>
              <List empty={t("admin.statuses.none")}>
                {mine.map((state) => (
                  <Row key={state.id}>
                    <StatusIcon kind={kind} />
                    <EditableText
                      aria-label={t("admin.statuses.nameOf", { name: state.name })}
                      className="flex-1 border-transparent"
                      disabled={!editable}
                      value={state.name}
                      onSave={(name) => send(update("workflow_state", state.id, { name }))}
                    />
                    {editable && (
                      <>
                        <ColorPicker
                          label={t("admin.statuses.colorOf", { name: state.name })}
                          value={state.color}
                          onChange={(color) => send(update("workflow_state", state.id, { color }))}
                        />
                        <IconButton
                          label={t("common.deleteName", { name: state.name })}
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
