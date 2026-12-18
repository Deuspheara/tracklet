/** The closing and archiving rules tried with values that are not saved. Nothing here writes. */

import { useMutation } from "@tanstack/react-query";
import { useState } from "react";
import type { AutomationDraft, AutomationEffect } from "@/api/generated";
import { previewAutomationMutation } from "@/api/generated/@tanstack/react-query.gen";
import { Select } from "@/components/tracklet/form";
import { Button } from "@/components/ui/button";
import { IssueReference } from "@/features/issue-detail/issue-reference";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";

export function RulePreview({
  teamId,
  saved,
  days,
  label,
}: {
  teamId: string;
  saved: AutomationDraft;
  days: number[];
  label: (days: number) => string;
}) {
  const { id: ws } = useWorkspace();
  const [open, setOpen] = useState(false);
  const [typed, setTyped] = useState<Partial<AutomationDraft>>({});
  const values = { ...saved, ...typed };
  const preview = useMutation(previewAutomationMutation());
  // An answer is shown only beside the values it was asked for.
  const asked = preview.variables?.body;
  const answer =
    asked?.close_after_days === values.close_after_days &&
    asked.archive_after_days === values.archive_after_days
      ? preview.data
      : undefined;

  const field = (key: keyof AutomationDraft, title: string) => (
    <div className="flex flex-wrap items-center justify-between gap-2">
      <span aria-hidden className="text-fg-secondary">
        {title}
      </span>
      <Select
        aria-label={title}
        value={values[key]}
        onChange={(e) => setTyped({ ...typed, [key]: +e.target.value })}
      >
        {[...new Set([...days, saved[key]])]
          .sort((a, b) => a - b)
          .map((value) => (
            <option key={value} value={value}>
              {label(value)}
            </option>
          ))}
      </Select>
    </div>
  );
  return (
    <div className="flex flex-col items-start gap-3">
      <Button
        variant="outline"
        aria-expanded={open}
        onClick={() => {
          preview.reset();
          setOpen(!open);
        }}
      >
        {t("automations.try")}
      </Button>
      {open && (
        <div className="flex w-full flex-col gap-3 rounded-(--radius-card) border border-subtle bg-raised p-4">
          <p className="text-xs text-fg-tertiary">{t("automations.try.description")}</p>
          {field("close_after_days", t("automations.try.close"))}
          {field("archive_after_days", t("automations.try.archive"))}
          <Button
            className="self-start aria-disabled:opacity-40"
            disabled={preview.isPending}
            focusableWhenDisabled
            onClick={() => preview.mutate({ path: { ws, team: teamId }, body: values })}
          >
            {preview.isPending ? t("common.loading") : t("automations.try.run")}
          </Button>
          <div aria-live="polite" className="flex flex-col gap-3">
            {answer && (
              <>
                <Effect
                  title={t("automations.try.closed", { count: answer.close.total })}
                  found={answer.close}
                />
                <Effect
                  title={t("automations.try.archived", { count: answer.archive.total })}
                  found={answer.archive}
                />
                <p className="text-xs text-fg-tertiary">{t("automations.try.direct")}</p>
              </>
            )}
          </div>
        </div>
      )}
    </div>
  );
}

/** One thing a rule would do: how many issues, the first few, and how many cannot be shown. */
export function Effect({ title, found }: { title: string; found: AutomationEffect }) {
  return (
    <div className="flex flex-col gap-1">
      <p className="font-medium text-fg">{title}</p>
      {found.examples.length > 0 && (
        <ul aria-label={title}>
          {found.examples.map((issue) => (
            <li key={issue.id}>
              <IssueReference issue={issue} />
            </li>
          ))}
        </ul>
      )}
      {found.hidden > 0 && (
        <p className="px-2 text-xs text-fg-tertiary">
          {t("automations.try.hidden", { count: found.hidden })}
        </p>
      )}
    </div>
  );
}
