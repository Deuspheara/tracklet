/** The steps a project goes through: name them, date them, tick them off. */
import { Diamond, Trash2 } from "lucide-react";
import { useState } from "react";
import { insert, remove, update, useRecords, useWrite } from "@/api/records";
import { ConfirmButton, EditableText, TextInput } from "@/components/tracklet/form";
import { IconButton } from "@/components/tracklet/icon-button";
import { Section } from "@/features/issue-detail/section";
import { dayToInput, inputToDay } from "@/lib/dates";

export function Milestones({ projectId }: { projectId: string }) {
  const { send, write } = useWrite();
  const rows = useRecords("milestone", { field: "project_id", value: projectId });
  const ordered = [...(rows.data ?? [])].sort((a, b) => (a.sort_key < b.sort_key ? -1 : 1));
  const [name, setName] = useState("");
  const add = () => {
    if (!name.trim()) return;
    void write(insert("milestone", { project_id: projectId, name: name.trim() })).then(() =>
      setName(""),
    );
  };

  return (
    <Section title="Milestones">
      <ul>
        {ordered.map((m) => (
          <li key={m.id} aria-label={m.name} className="flex items-center gap-2 px-2 py-1">
            <button
              type="button"
              aria-pressed={m.completed_at !== null}
              aria-label={`${m.name} is completed`}
              onClick={() =>
                send(
                  update("milestone", m.id, {
                    completed_at: m.completed_at === null ? Date.now() : null,
                  }),
                )
              }
              className="flex size-6 items-center justify-center rounded-md text-fg-tertiary hover:bg-popover-hover aria-pressed:text-brand"
            >
              <Diamond size={14} fill={m.completed_at === null ? "none" : "currentColor"} />
            </button>
            <EditableText
              aria-label="Milestone name"
              className="flex-1 border-transparent"
              value={m.name}
              onSave={(name) => send(update("milestone", m.id, { name }))}
            />
            <TextInput
              type="date"
              aria-label={`${m.name} target date`}
              value={m.target_date !== null ? dayToInput(m.target_date) : ""}
              onChange={(e) =>
                send(update("milestone", m.id, { target_date: inputToDay(e.target.value) }))
              }
            />
            <ConfirmButton
              title="Delete this milestone?"
              description={`Issues counted towards ${m.name} stay in the project.`}
              confirm="Delete"
              onConfirm={() => send(remove("milestone", m.id))}
              trigger={(open) => (
                <IconButton label={`Delete ${m.name}`} onClick={open}>
                  <Trash2 size={14} />
                </IconButton>
              )}
            />
          </li>
        ))}
      </ul>
      <form
        className="px-2 py-1"
        onSubmit={(e) => {
          e.preventDefault();
          add();
        }}
      >
        <TextInput
          aria-label="New milestone"
          placeholder="Add a milestone..."
          className="w-full"
          value={name}
          onChange={(e) => setName(e.target.value)}
        />
      </form>
    </Section>
  );
}
