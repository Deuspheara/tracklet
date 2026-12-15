import { Tooltip } from "@base-ui/react/tooltip";
import type { ReactElement } from "react";

// 44px for a finger on a tablet, 36px for a pointer.
export const SPOT =
  "relative flex size-9 shrink-0 items-center justify-center rounded-lg text-fg-tertiary hover:bg-row-hover hover:text-fg focus-visible:bg-row-hover in-data-[form=tablet]:size-11";

/** A label with its key, to the right of an icon: on hover and on keyboard focus alike. */
export function Tip({
  label,
  keys,
  children,
}: {
  label: string;
  keys?: string;
  children: ReactElement;
}) {
  return (
    <Tooltip.Root>
      <Tooltip.Trigger render={children} />
      <Tooltip.Portal>
        <Tooltip.Positioner side="right" sideOffset={8} className="z-50">
          <Tooltip.Popup className="flex items-center gap-2 rounded-md border border-panel bg-popover px-2 py-1 text-xs text-fg shadow-lg">
            {label}
            {keys && <kbd className="rounded bg-control px-1 text-fg-tertiary">{keys}</kbd>}
          </Tooltip.Popup>
        </Tooltip.Positioner>
      </Tooltip.Portal>
    </Tooltip.Root>
  );
}
