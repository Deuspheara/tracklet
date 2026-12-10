/**
 * The edge of the sidebar: drag it, or focus it and use the arrows; a double click restores the
 * usual width.
 */

import type { KeyboardEvent, PointerEvent } from "react";
import { t } from "@/i18n";
import { SIDEBAR_DEFAULT, SIDEBAR_MAX, SIDEBAR_MIN } from "./sidebar-width";

const STEP = 8;

export function ResizeHandle({
  width,
  onResize,
}: {
  width: number;
  onResize: (width: number) => void;
}) {
  const drag = (event: PointerEvent<HTMLDivElement>) => {
    // The sidebar starts at the window's left edge, so the pointer says its width.
    if (event.currentTarget.hasPointerCapture(event.pointerId)) onResize(event.clientX);
  };
  const keys = (event: KeyboardEvent) => {
    const next = {
      ArrowLeft: width - STEP,
      ArrowRight: width + STEP,
      Home: SIDEBAR_MIN,
      End: SIDEBAR_MAX,
    }[event.key];
    if (next === undefined) return;
    event.preventDefault();
    onResize(next);
  };
  return (
    <div className="relative z-10 w-0">
      {/* biome-ignore lint/a11y/useSemanticElements: a splitter takes focus, an <hr> does not */}
      <div
        role="separator"
        aria-orientation="vertical"
        aria-label={t("sidebar.width")}
        aria-valuenow={width}
        aria-valuemin={SIDEBAR_MIN}
        aria-valuemax={SIDEBAR_MAX}
        tabIndex={0}
        className="absolute inset-y-0 -left-1 w-2 cursor-col-resize touch-none hover:bg-control-active focus-visible:bg-control-active"
        onPointerDown={(event) => {
          event.preventDefault();
          event.currentTarget.setPointerCapture(event.pointerId);
        }}
        onPointerMove={drag}
        onDoubleClick={() => onResize(SIDEBAR_DEFAULT)}
        onKeyDown={keys}
      />
    </div>
  );
}
