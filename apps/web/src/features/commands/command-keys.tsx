/** Present once in the shell: the keys of every command, and the lists some of them open. */
import type { Shell } from "@/features/shell/shell-state";
import { useAppCommands } from "./app-commands";
import { SwitcherDialog } from "./switcher-dialog";
import { useCommandKeys } from "./use-command-keys";

export function CommandKeys({ shell }: { shell: Shell }) {
  useCommandKeys(useAppCommands(shell));
  return <SwitcherDialog />;
}
