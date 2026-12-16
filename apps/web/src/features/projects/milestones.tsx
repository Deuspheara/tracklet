/** The steps a project goes through: name them, date them, tick them off. */

import { Diamond, Trash2 } from "lucide-react";
import { useState } from "react";
import { insert, remove, update, useRecords, useWrite } from "@/api/records";
import { DateInput } from "@/components/tracklet/date-input";
import { ConfirmButton, EditableText, TextInput } from "@/components/tracklet/form";
import { IconButton } from "@/components/tracklet/icon-button";
import { Section } from "@/features/issue-detail/section";
import { t } from "@/i18n";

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
    <Section title={t("milestones.title")}>
      <ul>
        {ordered.map((m) => (
          <li key={m.id} aria-label={m.name} className="flex items-center gap-2 px-2 py-1">
            <button
              type="button"
              aria-pressed={m.completed_at !== null}
              aria-label={t("milestones.completed", { name: m.name })}
              onClick={() =>
                send(
                  update("milestone", m.id, {
                    completed_at: m.completed_at === null ? Date.now() : null,
                  }),
                )
              }
              className="flex size-6 items-center justify-center rounded-full text-fg-tertiary hover:bg-row-hover aria-pressed:text-brand"
            >
              <Diamond size={14} fill={m.completed_at === null ? "none" : "currentColor"} />
            </button>
            <EditableText
              aria-label={t("milestones.name")}
              className="flex-1 border-transparent bg-transparent"
              value={m.name}
              onSave={(name) => send(update("milestone", m.id, { name }))}
            />
            <DateInput
              aria-label={t("milestones.targetDate", { name: m.name })}
              value={m.target_date}
              onSave={(target_date) => send(update("milestone", m.id, { target_date }))}
            />
            <ConfirmButton
              title={t("milestones.deleteTitle")}
              description={t("milestones.deleteNote", { name: m.name })}
              confirm={t("common.delete")}
              onConfirm={() => send(remove("milestone", m.id))}
              trigger={(open) => (
                <IconButton label={t("common.deleteName", { name: m.name })} onClick={open}>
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
          maxLength={120}
          aria-label={t("milestones.new")}
          placeholder={t("milestones.add")}
          className="w-full"
          value={name}
          onChange={(e) => setName(e.target.value)}
        />
      </form>
    </Section>
  );
}
