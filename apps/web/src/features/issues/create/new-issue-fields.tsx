/** The new-issue form. */

import { zodResolver } from "@hookform/resolvers/zod";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { ChevronRight, ListTree, Paperclip, X } from "lucide-react";
import { useState } from "react";
import { useForm } from "react-hook-form";
import { toast } from "sonner";
import type { IssueSummary } from "@/api/generated";
import { createIssueMutation } from "@/api/generated/@tanstack/react-query.gen";
import { IconButton } from "@/components/tracklet/icon-button";
import { TeamMark } from "@/components/tracklet/logo";
import { Button } from "@/components/ui/button";
import { DialogTitle } from "@/components/ui/dialog";
import { Switch } from "@/components/ui/switch";
import { Textarea } from "@/components/ui/textarea";
import { hasText } from "@/features/drafts/model";
import { useDraftWrites } from "@/features/drafts/use-draft-writes";
import { RichTextEditor } from "@/features/editor/lazy-editor";
import { pickFiles } from "@/features/files/types";
import { useUpload } from "@/features/files/upload";
import type { IssueDraft } from "@/features/shell/shell-state";
import { useWorkspace } from "@/features/workspace/context";
import { invalidate } from "@/features/workspace/live";
import { teamColor } from "@/features/workspace/lookups";
import { t } from "@/i18n";
import { Picker } from "../pickers/picker";
import { Chip } from "./chip";
import {
  defaultState,
  initialForm,
  type NewIssueForm,
  newIssueSchema,
  toRequest,
  useValues,
} from "./form";
import { NewIssueFiles } from "./new-issue-files";
import { NewIssueProperties } from "./new-issue-properties";
import { TemplateChip } from "./template-chip";
import { useComposerText } from "./use-composer-text";

export function NewIssueFields({ draft, onClose }: { draft: IssueDraft; onClose: () => void }) {
  const { id: ws, slug, directory, lookups } = useWorkspace();
  const client = useQueryClient();
  const navigate = useNavigate();
  const text = useComposerText(draft.saved?.data.description);
  const [more, setMore] = useState(false);
  const [adding, setAdding] = useState(false);
  const form = useForm<NewIssueForm>({
    resolver: zodResolver(newIssueSchema),
    defaultValues: initialForm(directory, draft),
  });
  const values = useValues(form);
  const team = lookups.teams.get(values.teamId);
  const create = useMutation(createIssueMutation());
  const drafts = useDraftWrites(draft);
  const [files, setFiles] = useState<File[]>([]);
  const { upload } = useUpload();
  /** The editor's own way in (paste, drop, `/`): the files wait here, none goes in the text. */
  const keep = async (chosen: File[]) => {
    setFiles((kept) => [...kept, ...chosen]);
    return [];
  };

  const submit = form.handleSubmit(async (checked) => {
    if (create.isPending) return;
    let issue: IssueSummary;
    try {
      issue = await create.mutateAsync({
        path: { ws },
        body: toRequest(checked, text.lines, draft),
      });
    } catch {
      return; // Reported by the mutation; what was typed stays.
    }
    void invalidate(client, ws, new Set(["listIssues", "getIssue", "listProjects"]));
    drafts.discard();
    // Not waited for: the issue exists, and a form left open meanwhile could file it twice or close
    // the next one. A refused file is told by name.
    if (files.length > 0) void upload(files, issue.id);
    const identifier = issue.identifier;
    toast.success(t("new.created", { identifier }), {
      action: {
        label: t("new.view"),
        onClick: () =>
          void navigate({ to: "/$slug/issue/$identifier", params: { slug, identifier } }),
      },
    });
    if (more) {
      form.reset({ ...checked, title: "", subIssues: "" });
      text.show([]);
      setFiles([]);
      form.setFocus("title");
    } else onClose();
  });

  return (
    <form
      onSubmit={submit}
      onKeyDown={(e) => {
        if (e.key === "Enter" && (e.metaKey || e.ctrlKey) && !e.defaultPrevented) void submit();
      }}
      className="flex flex-col"
    >
      <div className="flex items-center gap-2 px-5 pt-4">
        <Picker
          label={t("projects.team")}
          placeholder={t("new.teamHint")}
          selected={[values.teamId]}
          options={directory.teams.map((item) => ({
            id: item.id,
            label: item.name,
            icon: <TeamMark name={item.name} color={teamColor(item)} size={16} />,
          }))}
          onSelect={(teamId) => {
            // A status and labels belong to a team.
            form.setValue("teamId", teamId);
            form.setValue("stateId", defaultState(directory, teamId));
            form.setValue("labelIds", []);
          }}
          trigger={
            <Chip
              aria-label={t("new.teamValue", { name: team?.name ?? "" })}
              icon={team && <TeamMark name={team.name} color={teamColor(team)} size={14} />}
            >
              {team?.key}
            </Chip>
          }
        />
        <ChevronRight size={12} className="text-fg-quaternary" aria-hidden />
        <DialogTitle className="text-sm font-medium text-fg">
          {draft.parentId ? t("new.subTitle") : t("new.title")}
        </DialogTitle>
        <IconButton label={t("common.close")} className="ml-auto" onClick={onClose}>
          <X size={16} />
        </IconButton>
      </div>
      <div className="px-5 pt-3">
        <input
          // biome-ignore lint/a11y/noAutofocus: the dialog exists to type this
          autoFocus
          aria-label={t("new.issueTitle")}
          aria-invalid={!!form.formState.errors.title}
          placeholder={t("new.issueTitle")}
          autoComplete="off"
          className="w-full bg-transparent text-title font-semibold text-fg outline-none placeholder:text-fg-quaternary"
          {...form.register("title")}
        />
        {form.formState.errors.title && (
          <p role="alert" className="mt-1 text-xs text-danger">
            {form.formState.errors.title.message}
          </p>
        )}
        <div className="mt-3 max-h-60 overflow-y-auto">
          <RichTextEditor
            label={t("new.description")}
            placeholder={t("new.descriptionHint")}
            className="min-h-16"
            content={text.shown}
            revision={text.revision}
            onChange={text.setLines}
            onSubmit={() => void submit()}
            onFiles={keep}
          />
        </div>
        <NewIssueFiles files={files} onChange={setFiles} />
        {(values.subIssues || adding) && (
          <Textarea
            aria-label={t("new.subIssues")}
            placeholder={t("new.subHint")}
            className="mt-2 min-h-16"
            {...form.register("subIssues")}
          />
        )}
      </div>
      <NewIssueProperties form={form}>
        <TemplateChip form={form} onApply={text.showMarkdown} choosing={draft.template} />
        <Chip
          aria-label={t("issue.attach")}
          icon={<Paperclip size={14} />}
          onClick={() => void pickFiles().then(keep)}
        />
        {!values.subIssues && !adding && (
          <Chip
            aria-label={t("new.addSubs")}
            icon={<ListTree size={14} />}
            onClick={() => setAdding(true)}
          />
        )}
      </NewIssueProperties>
      <div className="flex items-center justify-end gap-4 border-t border-subtle px-5 py-3">
        {/* biome-ignore lint/a11y/noLabelWithoutControl: the Switch inside is the control */}
        <label className="flex items-center gap-2 text-fg-secondary">
          <Switch size="sm" checked={more} onCheckedChange={setMore} />
          {t("new.more")}
        </label>
        {hasText(values, text.lines) && (
          <Button
            type="button"
            variant="ghost"
            disabled={drafts.isSaving}
            onClick={() => {
              if (files.length > 0) toast.info(t("new.filesNotDrafted"));
              void drafts.save(form.getValues(), text.lines).then(onClose);
            }}
          >
            {t("new.saveDraft")}
          </Button>
        )}
        <Button type="submit" disabled={create.isPending}>
          {create.isPending ? t("new.creating") : t("new.create")}
        </Button>
      </div>
    </form>
  );
}
