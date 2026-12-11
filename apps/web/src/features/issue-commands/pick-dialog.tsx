/** The choice asked for by a key or the command menu, in the middle of the window. */

import { useMutation, useQueryClient } from "@tanstack/react-query";
import { addRelationMutation } from "@/api/generated/@tanstack/react-query.gen";
import { Dialog, DialogContent, DialogTitle } from "@/components/ui/dialog";
import { IssueSearchDialog } from "@/features/issues/pickers/issue-search";
import { PickerList } from "@/features/issues/pickers/picker-list";
import { useIssueChanges } from "@/features/issues/use-bulk";
import { useWorkspace } from "@/features/workspace/context";
import { invalidate } from "@/features/workspace/live";
import { t } from "@/i18n";
import { RELATION_ACTIONS, useChoices } from "./choices";
import { type Picking, setPicking, usePicking } from "./pick-store";
import { isSearchPick, type ListPick, type SearchPick } from "./types";

export function PickDialog() {
  const picking = usePicking();
  if (!picking) return null;
  const close = () => setPicking(null);
  const { pick, issues } = picking;
  if (isSearchPick(pick)) {
    return <OtherIssue pick={pick} issues={issues} onClose={close} />;
  }
  return (
    <Dialog open onOpenChange={(open) => !open && close()}>
      <DialogContent
        showCloseButton={false}
        className="top-[22vh] translate-y-0 gap-0 overflow-hidden p-0 sm:max-w-sm"
      >
        <DialogTitle className="sr-only">
          {issues.length === 1
            ? issues[0]?.identifier
            : t("cmd.issueCount", { count: issues.length })}
        </DialogTitle>
        {/* Another list is another menu: its search starts afresh. */}
        <Listed key={pick} pick={pick} picking={picking} close={close} />
      </DialogContent>
    </Dialog>
  );
}

function Listed({ pick, picking, close }: { pick: ListPick; picking: Picking; close: () => void }) {
  const choices = useChoices(pick, picking.issues);
  return (
    <PickerList
      {...choices}
      label={choices.title}
      onSelect={(id) => {
        const next = choices.choose(id);
        if (!choices.multiple) close();
        else if (next) setPicking({ pick, issues: next });
      }}
    />
  );
}

function OtherIssue({
  pick,
  issues,
  onClose,
}: {
  pick: SearchPick;
  issues: Picking["issues"];
  onClose: () => void;
}) {
  const { id: ws } = useWorkspace();
  const client = useQueryClient();
  const { change } = useIssueChanges();
  const relate = useMutation({
    ...addRelationMutation(),
    onSettled: () => invalidate(client, ws, new Set(["listIssues", "getIssue"])),
  });
  const [first] = issues;
  if (!first) return null;
  return (
    <IssueSearchDialog
      title={pick === "parent" ? t("pick.parentIssue") : RELATION_ACTIONS[pick].replace("…", "")}
      exclude={issues.map((i) => i.id)}
      onPick={(other) =>
        pick === "parent"
          ? change(issues, { parent_id: other.id })
          : relate.mutate({ path: { ws, issue: first.id }, body: { kind: pick, other: other.id } })
      }
      onClose={onClose}
    />
  );
}
