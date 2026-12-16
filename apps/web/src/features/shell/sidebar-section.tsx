import { ChevronDown } from "lucide-react";
import type { ReactNode } from "react";
import { useOpen } from "./folded";

/** A titled group of sidebar rows that folds. */
export function SidebarSection({
  id,
  title,
  children,
}: {
  /** Names the remembered fold, the same in every language. */
  id: string;
  title: string;
  children: ReactNode;
}) {
  const [open, toggle] = useOpen(id);
  return (
    <div className="mt-[18px] flex shrink-0 flex-col">
      <button
        type="button"
        aria-expanded={open}
        onClick={toggle}
        className="mx-3.5 mb-[0.4px] flex h-7 items-center gap-1 self-start rounded-(--radius-item) px-1 text-xs font-medium text-fg-meta hover:text-fg"
      >
        {title}
        <ChevronDown size={12} className={open ? "" : "-rotate-90"} aria-hidden />
      </button>
      {open && children}
    </div>
  );
}
