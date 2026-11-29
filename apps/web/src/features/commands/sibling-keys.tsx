/** `⌥↑` and `⌥↓` on the page of a project, cycle, view or initiative: the one beside it. */
import { useWorkspace } from "@/features/workspace/context";
import { neighbours, useSiblingCommands } from "./siblings";
import type { SwitchKind } from "./switcher-store";
import { usePages } from "./use-pages";

export function SiblingKeys({ kind, id }: { kind: Exclude<SwitchKind, "workspace">; id: string }) {
  const { lookups } = useWorkspace();
  const { options, go } = usePages(kind);
  // A cycle's neighbours are those of its team.
  const team = kind === "cycle" ? lookups.cycles.get(id)?.team_id : undefined;
  const ids = options
    .map((o) => o.id)
    .filter((other) => !team || lookups.cycles.get(other)?.team_id === team);
  useSiblingCommands(neighbours(ids, id), go);
  return null;
}
