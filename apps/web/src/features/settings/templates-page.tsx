/** Starting points for new issues. */
import { Pencil, Trash2 } from "lucide-react";
import { useState } from "react";
import { insert, remove, update, useRecords, useWrite } from "@/api/records";
import type { IssueTemplateRecord } from "@/api/records.gen";
import { ConfirmButton, FIELD, Field, Select, TextInput } from "@/components/tracklet/form";
import { IconButton } from "@/components/tracklet/icon-button";
import { List, Row, Section } from "@/components/tracklet/page";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogTitle } from "@/components/ui/dialog";
import { useWorkspace } from "@/features/workspace/context";
import { PRIORITIES } from "@/lib/priority";
import { SettingsPage } from "./settings-page";

export function TemplatesPage() {
  const { lookups } = useWorkspace();
  const templates = useRecords("issue_template");
  const { send } = useWrite();
  /** `null` is closed; an empty object is a new template. */
  const [editing, setEditing] = useState<Partial<IssueTemplateRecord> | null>(null);
  return (
    <SettingsPage
      title="Templates"
      description="Starting points for new issues."
      actions={<Button onClick={() => setEditing({})}>New template</Button>}
    >
      <Section title="All templates">
        <List empty={templates.isPending ? "Loading..." : "No templates yet"}>
          {(templates.data ?? []).map((t) => (
            <Row key={t.id}>
              <div className="mr-auto min-w-0">
                <p className="truncate font-medium text-fg">{t.name}</p>
                <p className="truncate text-xs text-fg-tertiary">
                  {t.team_id ? lookups.teams.get(t.team_id)?.name : "Whole workspace"}
                  {t.title && ` · ${t.title}`}
                </p>
              </div>
              <IconButton label={`Edit ${t.name}`} onClick={() => setEditing(t)}>
                <Pencil size={14} />
              </IconButton>
              <ConfirmButton
                title={`Delete the template “${t.name}”?`}
                description="Issues made from it stay."
                confirm="Delete template"
                onConfirm={() => send(remove("issue_template", t.id))}
                trigger={(open) => (
                  <IconButton label={`Delete ${t.name}`} onClick={open}>
                    <Trash2 size={14} />
                  </IconButton>
                )}
              />
            </Row>
          ))}
        </List>
      </Section>
      <Dialog open={editing !== null} onOpenChange={(open) => !open && setEditing(null)}>
        <DialogContent className="gap-3 p-5 sm:max-w-lg">
          <DialogTitle>{editing?.id ? "Edit template" : "New template"}</DialogTitle>
          {editing && <TemplateForm template={editing} onDone={() => setEditing(null)} />}
        </DialogContent>
      </Dialog>
    </SettingsPage>
  );
}

function TemplateForm({
  template,
  onDone,
}: {
  template: Partial<IssueTemplateRecord>;
  onDone: () => void;
}) {
  const { directory } = useWorkspace();
  const { write, isPending } = useWrite();
  const [form, setForm] = useState({
    name: template.name ?? "",
    team_id: template.team_id ?? null,
    title: template.title ?? "",
    description: template.description ?? "",
    priority: template.priority ?? 0,
    sub_issues: template.sub_issues ?? "",
  });
  const set = (next: Partial<typeof form>) => setForm({ ...form, ...next });
  return (
    <form
      className="flex flex-col gap-3"
      onSubmit={(e) => {
        e.preventDefault();
        // The team of a template is chosen when it is made.
        const { team_id, ...changes } = form;
        const change = template.id
          ? update("issue_template", template.id, changes)
          : insert("issue_template", { ...form });
        write(change).then(onDone, () => {});
      }}
    >
      <Field label="Name">
        {(id) => (
          <TextInput id={id} value={form.name} onChange={(e) => set({ name: e.target.value })} />
        )}
      </Field>
      {!template.id && (
        <Field label="Team">
          {(id) => (
            <Select
              id={id}
              value={form.team_id ?? ""}
              onChange={(e) => set({ team_id: e.target.value || null })}
            >
              <option value="">Whole workspace</option>
              {directory.teams.map((t) => (
                <option key={t.id} value={t.id}>
                  {t.name}
                </option>
              ))}
            </Select>
          )}
        </Field>
      )}
      <Field label="Issue title">
        {(id) => (
          <TextInput id={id} value={form.title} onChange={(e) => set({ title: e.target.value })} />
        )}
      </Field>
      <Field label="Description">
        {(id) => (
          <textarea
            id={id}
            rows={5}
            className={`${FIELD} h-auto py-2`}
            value={form.description}
            onChange={(e) => set({ description: e.target.value })}
          />
        )}
      </Field>
      <Field label="Priority">
        {(id) => (
          <Select
            id={id}
            value={form.priority}
            onChange={(e) => set({ priority: Number(e.target.value) })}
          >
            {PRIORITIES.map((p, value) => (
              <option key={p} value={value}>
                {p}
              </option>
            ))}
          </Select>
        )}
      </Field>
      <Field label="Sub-issues" hint="One title per line.">
        {(id) => (
          <textarea
            id={id}
            rows={3}
            className={`${FIELD} h-auto py-2`}
            value={form.sub_issues}
            onChange={(e) => set({ sub_issues: e.target.value })}
          />
        )}
      </Field>
      <Button type="submit" disabled={!form.name.trim() || isPending}>
        Save template
      </Button>
    </form>
  );
}
