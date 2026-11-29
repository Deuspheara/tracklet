/** Goes to a project, cycle, view, initiative or workspace chosen by name. */
import { Dialog, DialogContent, DialogTitle } from "@/components/ui/dialog";
import { PickerList } from "@/features/issues/pickers/picker-list";
import { openSwitcher, type SwitchKind, useSwitching } from "./switcher-store";
import { usePages } from "./use-pages";

const TITLES: Record<SwitchKind, string> = {
  project: "Open project",
  cycle: "Open cycle",
  view: "Open view",
  initiative: "Open initiative",
  workspace: "Switch workspace",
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
        <DialogTitle className="sr-only">{TITLES[kind]}</DialogTitle>
        <Choose key={kind} kind={kind} />
      </DialogContent>
    </Dialog>
  );
}

function Choose({ kind }: { kind: SwitchKind }) {
  const { options, go } = usePages(kind);
  return (
    <PickerList
      label={TITLES[kind]}
      placeholder={`${TITLES[kind]}...`}
      options={options}
      selected={[]}
      onSelect={(id) => {
        openSwitcher(null);
        go(id);
      }}
    />
  );
}
