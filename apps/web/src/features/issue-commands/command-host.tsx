/** Present once in the shell: listens for the issue and undo keys and shows the choice asked for. */
import { useUndoKeys } from "@/features/undo/use-undo-keys";
import { PickDialog } from "./pick-dialog";
import { useIssueKeys } from "./use-issue-keys";

export function IssueCommandHost() {
  useIssueKeys();
  useUndoKeys();
  return <PickDialog />;
}
