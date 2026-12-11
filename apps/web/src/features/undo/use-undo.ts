/** Taking back and doing again what the history holds. */

import { useQueryClient } from "@tanstack/react-query";
import { toast } from "sonner";
import { errorMessage } from "@/api/errors";
import { restoreIssue, trashIssue } from "@/api/generated";
import { archive, unarchive, update, useWrite } from "@/api/records";
import { useUpdateIssue } from "@/features/issues/mutations";
import { asFields } from "@/features/issues/patch";
import { useWorkspace } from "@/features/workspace/context";
import { staleReads } from "@/features/workspace/invalidation";
import { invalidate } from "@/features/workspace/live";
import { t } from "@/i18n";
import { type Step, takeAgain, takeBack } from "./store";

export function useUndo() {
  const { id: ws } = useWorkspace();
  const client = useQueryClient();
  // What undoing does is not itself something to undo.
  const one = useUpdateIssue({ record: false });
  const { write } = useWrite();
  const refresh = () => invalidate(client, ws, staleReads(["issue"]), ["issue"]);

  const apply = async (step: Step, back: boolean) => {
    if (step.kind === "patch") {
      const [first] = step.changes;
      if (step.changes.length === 1 && first) {
        one(first.id, back ? first.before : first.after);
      } else {
        await write(
          ...step.changes.map((c) => update("issue", c.id, asFields(back ? c.before : c.after))),
        );
        await refresh();
      }
    } else if (step.kind === "archive") {
      const change = back ? unarchive : archive;
      await write(...step.ids.map((id) => change("issue", id)));
    } else {
      const send = back ? restoreIssue : trashIssue;
      for (const issue of step.ids) await send({ path: { ws, issue }, throwOnError: true });
      await refresh();
    }
  };

  const run = (step: Step | undefined, back: boolean) => {
    if (!step) {
      toast(back ? t("chrome.undo.nothing") : t("chrome.undo.nothingRedo"));
      return;
    }
    apply(step, back).then(
      () => toast(t(back ? "chrome.undo.undone" : "chrome.undo.redone", { what: step.what })),
      (error) => toast.error(errorMessage(error)),
    );
  };

  return {
    undo: () => run(takeBack(ws), true),
    redo: () => run(takeAgain(ws), false),
    /** One step, from the button of the note that announced it. */
    revert: (step: Step) => {
      const found = takeBack(ws, step);
      if (found) run(found, true);
    },
  };
}
