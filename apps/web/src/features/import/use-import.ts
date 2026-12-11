/** Reading a CSV file into a team: a report first, then the filing, which can be undone. */

import { useMutation, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { toast } from "sonner";
import { errorMessage } from "@/api/errors";
import { type Column, type ImportReport, trashIssue } from "@/api/generated";
import { importIssuesMutation } from "@/api/generated/@tanstack/react-query.gen";
import { useWorkspace } from "@/features/workspace/context";
import { invalidate } from "@/features/workspace/live";
import { t } from "@/i18n";

export function useImport() {
  const { id: ws } = useWorkspace();
  const client = useQueryClient();
  const send = useMutation(importIssuesMutation());
  const [report, setReport] = useState<ImportReport | null>(null);
  // What was chosen counts at once, before the report that follows from it arrives.
  const [chosen, setChosen] = useState<(Column | null)[]>();
  const [undoing, setUndoing] = useState(false);
  const refresh = () => invalidate(client, ws, new Set(["listIssues", "getDirectory"]));

  const run = (
    team_id: string,
    csv: string,
    dry_run: boolean,
    /** `"guess"` to let the headers say; else what was chosen last. */
    columns: (Column | null)[] | "guess" | undefined = chosen,
  ) => {
    const asked = columns === "guess" ? undefined : columns;
    setChosen(asked);
    send.mutate(
      { path: { ws }, body: { team_id, csv, dry_run, columns: asked } },
      {
        onSuccess: (answer) => {
          setReport(answer);
          if (!dry_run) void refresh();
        },
      },
    );
  };

  /** Delete what was just filed; each issue can still be restored from the archive. */
  const undo = async () => {
    setUndoing(true);
    try {
      for (const issue of report?.created ?? []) {
        await trashIssue({ path: { ws, issue }, throwOnError: true });
      }
      toast.success(t("import.undone"));
      setReport(null);
    } catch (error) {
      toast.error(errorMessage(error));
    } finally {
      setUndoing(false);
      void refresh();
    }
  };

  return {
    report,
    columns: chosen ?? report?.columns ?? [],
    isBusy: send.isPending || undoing,
    run,
    undo,
    reset: () => {
      setReport(null);
      setChosen(undefined);
    },
  };
}
