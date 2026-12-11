/** Changes to one or many issues at once, from the bulk bar and the right-click menu. */

import { useQueryClient } from "@tanstack/react-query";
import { toast } from "sonner";
import { errorMessage } from "@/api/errors";
import type { IssuePatch, IssueSummary } from "@/api/generated";
import { trashIssue } from "@/api/generated";
import { update, useWrite } from "@/api/records";
import { record } from "@/features/undo/store";
import { useUndo } from "@/features/undo/use-undo";
import { useWorkspace } from "@/features/workspace/context";
import { invalidate } from "@/features/workspace/live";
import { t } from "@/i18n";
import { useUpdateIssue } from "./mutations";
import { asFields, inverse } from "./patch";

export function useIssueChanges() {
  const { id: ws } = useWorkspace();
  const client = useQueryClient();
  const one = useUpdateIssue();
  const { write } = useWrite();
  const { revert } = useUndo();
  const refresh = () => invalidate(client, ws, new Set(["listIssues", "getIssue", "listProjects"]));

  /** Each issue its own change, together; a single one shows it at once. */
  const changeEach = (changes: { issue: IssueSummary; patch: IssuePatch }[]) => {
    const [first] = changes;
    if (changes.length === 1 && first) return one(first.issue.id, first.patch);
    const writes = changes.map(({ issue, patch }) => update("issue", issue.id, asFields(patch)));
    record(ws, {
      kind: "patch",
      what: t("cmd.issueCount", { count: changes.length }),
      changes: changes.map(({ issue, patch }) => ({
        id: issue.id,
        before: inverse(issue, patch),
        after: patch,
      })),
    });
    // The failure is reported by the write itself.
    write(...writes).then(refresh, () => {});
  };

  /** The same change to every issue given. */
  const change = (issues: IssueSummary[], patch: IssuePatch) =>
    changeEach(issues.map((issue) => ({ issue, patch })));

  const trash = async (issues: IssueSummary[]) => {
    try {
      for (const issue of issues) {
        await trashIssue({ path: { ws, issue: issue.id }, throwOnError: true });
      }
    } catch (error) {
      toast.error(errorMessage(error));
      return;
    } finally {
      void refresh();
    }
    const what =
      (issues.length === 1 && issues[0]?.identifier) ||
      t("cmd.issueCount", { count: issues.length });
    const step = record(ws, { kind: "trash", what, ids: issues.map((i) => i.id) });
    toast(t("toast.deleted", { what }), {
      action: { label: t("common.undo"), onClick: () => revert(step) },
    });
  };

  return { change, changeEach, trash };
}
