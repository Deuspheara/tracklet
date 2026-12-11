/** Start the new issue from a template: what it says replaces what was not typed. */

import { LayoutTemplate } from "lucide-react";
import { useRef, useState } from "react";
import type { UseFormReturn } from "react-hook-form";
import { useRecords } from "@/api/records";
import type { IssueTemplateRecord } from "@/api/records.gen";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { Picker } from "../pickers/picker";
import { Chip } from "./chip";
import { type NewIssueForm, useValues } from "./form";

export function TemplateChip({
  form,
  onApply,
  choosing = false,
}: {
  /** Open on the list of templates. */
  choosing?: boolean;
  form: UseFormReturn<NewIssueForm>;
  /** The template's description, for the editor to take. */
  onApply: (markdown: string) => void;
}) {
  const { lookups } = useWorkspace();
  const { teamId } = useValues(form);
  const templates = useRecords("issue_template");
  const [applied, setApplied] = useState<string | null>(null);
  const [open, setOpen] = useState(choosing);
  /** The title the last template wrote, which the next may replace. */
  const written = useRef("");
  const offered = (templates.data ?? [])
    .filter((item) => !item.team_id || item.team_id === teamId)
    .sort((a, b) => a.name.localeCompare(b.name));
  if (offered.length === 0) return null;

  const apply = (template: IssueTemplateRecord) => {
    const values = form.getValues();
    if (!values.title || values.title === written.current) {
      form.setValue("title", template.title);
      written.current = template.title;
    }
    const states = lookups.teams.get(teamId)?.states ?? [];
    if (states.some((s) => s.id === template.state_id)) {
      form.setValue("stateId", template.state_id ?? "");
    }
    form.setValue("priority", template.priority);
    if (template.assignee_id) form.setValue("assigneeId", template.assignee_id);
    form.setValue(
      "labelIds",
      template.label_ids.filter((id) => {
        const label = lookups.labels.get(id);
        return label && (!label.team_id || label.team_id === teamId);
      }),
    );
    form.setValue("projectId", template.project_id);
    form.setValue("estimate", template.estimate);
    form.setValue("subIssues", template.sub_issues);
    setApplied(template.id);
    onApply(template.description);
  };

  return (
    <Picker
      open={open}
      onOpenChange={setOpen}
      label={t("new.template")}
      placeholder={t("new.templateHint")}
      options={offered.map((item) => ({ id: item.id, label: item.name }))}
      selected={applied ? [applied] : []}
      onSelect={(id) => {
        const template = offered.find((item) => item.id === id);
        if (template) apply(template);
      }}
      trigger={
        <Chip aria-label={t("new.template")} icon={<LayoutTemplate size={14} />}>
          {offered.find((item) => item.id === applied)?.name}
        </Chip>
      }
    />
  );
}
