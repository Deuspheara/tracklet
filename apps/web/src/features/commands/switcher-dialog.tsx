/** Goes to a project, cycle, view, initiative or workspace chosen by name. */

import { Dialog, DialogContent, DialogTitle } from "@/components/ui/dialog";
import { PickerList } from "@/features/issues/pickers/picker-list";
import { t } from "@/i18n";
import { openSwitcher, type SwitchKind, useSwitching } from "./switcher-store";
import { usePages } from "./use-pages";

/** The title and the placeholder of each. */
const TITLES: Record<SwitchKind, [title: string, placeholder: string]> = {
  project: [t("commands.switcher.project"), t("commands.switcher.projectPlaceholder")],
  cycle: [t("commands.switcher.cycle"), t("commands.switcher.cyclePlaceholder")],
  view: [t("commands.switcher.view"), t("commands.switcher.viewPlaceholder")],
  initiative: [t("commands.switcher.initiative"), t("commands.switcher.initiativePlaceholder")],
  workspace: [t("commands.switcher.workspace"), t("commands.switcher.workspacePlaceholder")],
};

export function SwitcherDialog() {
  const kind = useSwitching();
  if (!kind) return null;
  return (
    <Dialog open onOpenChange={(open) => !open && openSwitcher(null)}>
      <DialogContent
        showCloseButton={false}
        className="top-[22vh] translate-y-0 gap-0 overflow-hidden p-0 sm:max-w-sm"
      >
        <DialogTitle className="sr-only">{TITLES[kind][0]}</DialogTitle>
        <Choose key={kind} kind={kind} />
      </DialogContent>
    </Dialog>
  );
}

function Choose({ kind }: { kind: SwitchKind }) {
  const { options, go } = usePages(kind);
  return (
    <PickerList
      label={TITLES[kind][0]}
      placeholder={TITLES[kind][1]}
      options={options}
      selected={[]}
      onSelect={(id) => {
        openSwitcher(null);
        go(id);
      }}
    />
  );
}
