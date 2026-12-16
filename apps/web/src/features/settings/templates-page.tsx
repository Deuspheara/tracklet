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
import { t } from "@/i18n";
import { PRIORITIES } from "@/lib/priority";
import { useLast } from "@/lib/use-last";
import { SettingsPage } from "./settings-page";

export function TemplatesPage() {
  const { lookups } = useWorkspace();
  const templates = useRecords("issue_template");
  const { send } = useWrite();
  /** `null` is closed; an empty object is a new template. */
  const [editing, setEditing] = useState<Partial<IssueTemplateRecord> | null>(null);
  const shown = useLast(editing);
  return (
    <SettingsPage
      title={t("settings.templates")}
      description={t("admin.templates.description")}
      actions={<Button onClick={() => setEditing({})}>{t("admin.templates.new")}</Button>}
    >
      <Section title={t("admin.templates.all")}>
        <List empty={templates.isPending ? t("common.loading") : t("admin.templates.empty")}>
          {(templates.data ?? []).map((template) => (
            <Row key={template.id}>
              <div className="mr-auto min-w-0">
                <p className="truncate font-medium text-fg">{template.name}</p>
                <p className="truncate text-xs text-fg-tertiary">
                  {template.team_id
                    ? lookups.teams.get(template.team_id)?.name
                    : t("admin.wholeWorkspace")}
                  {template.title && ` · ${template.title}`}
                </p>
              </div>
              <IconButton
                label={t("admin.templates.edit", { name: template.name })}
                onClick={() => setEditing(template)}
              >
                <Pencil size={14} />
              </IconButton>
              <ConfirmButton
                title={t("admin.templates.delete.title", { name: template.name })}
                description={t("admin.templates.delete.description")}
                confirm={t("admin.templates.delete.confirm")}
                onConfirm={() => send(remove("issue_template", template.id))}
                trigger={(open) => (
                  <IconButton
                    label={t("common.deleteName", { name: template.name })}
                    onClick={open}
                  >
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
          <DialogTitle>
            {t(shown?.id ? "admin.templates.editTitle" : "admin.templates.new")}
          </DialogTitle>
          {shown && <TemplateForm template={shown} onDone={() => setEditing(null)} />}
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
      <Field label={t("common.name")}>
        {(id) => (
          <TextInput id={id} value={form.name} onChange={(e) => set({ name: e.target.value })} />
        )}
      </Field>
      {!template.id && (
        <Field label={t("projects.team")}>
          {(id) => (
            <Select
              id={id}
              value={form.team_id ?? ""}
              onChange={(e) => set({ team_id: e.target.value || null })}
            >
              <option value="">{t("admin.wholeWorkspace")}</option>
              {directory.teams.map((each) => (
                <option key={each.id} value={each.id}>
                  {each.name}
                </option>
              ))}
            </Select>
          )}
        </Field>
      )}
      <Field label={t("admin.templates.issueTitle")}>
        {(id) => (
          <TextInput id={id} value={form.title} onChange={(e) => set({ title: e.target.value })} />
        )}
      </Field>
      <Field label={t("issue.description")}>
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
      <Field label={t("field.priority")}>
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
      <Field label={t("admin.templates.subIssues")} hint={t("admin.templates.subIssues.hint")}>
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
        {t("admin.templates.save")}
      </Button>
    </form>
  );
}
