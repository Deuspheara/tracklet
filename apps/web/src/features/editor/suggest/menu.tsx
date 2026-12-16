/** The list under the cursor that `@` and `/` open. Arrows move, Enter or Tab chooses. */

import { type ReactNode, type Ref, useImperativeHandle, useState } from "react";
import { t } from "@/i18n";

export interface MenuItem {
  id: string;
  label: string;
  hint?: string;
  icon?: ReactNode;
}

export interface MenuHandle {
  /** Whether the key was the menu's. */
  onKey: (key: string) => boolean;
}

export function SuggestionList<T extends MenuItem>({
  items,
  choose,
  ref,
}: {
  items: T[];
  choose: (item: T) => void;
  ref?: Ref<MenuHandle>;
}) {
  const [at, setAt] = useState(0);
  const [listed, setListed] = useState(items);
  if (listed !== items) {
    setListed(items);
    setAt(0);
  }
  useImperativeHandle(ref, () => ({
    onKey: (key) => {
      const item = items[at];
      if (!item) return false;
      if (key === "ArrowDown") setAt((at + 1) % items.length);
      else if (key === "ArrowUp") setAt((at + items.length - 1) % items.length);
      else if (key === "Enter" || key === "Tab") choose(item);
      else return false;
      return true;
    },
  }));

  if (items.length === 0) return null;
  return (
    <div
      role="listbox"
      aria-label={t("editor.suggestions")}
      className="max-h-72 w-64 overflow-y-auto rounded-(--radius-card) border border-subtle bg-popover p-1 shadow-lg"
    >
      {items.map((item, i) => (
        <button
          key={item.id}
          type="button"
          role="option"
          aria-selected={i === at}
          ref={(element) => {
            if (i === at) element?.scrollIntoView({ block: "nearest" });
          }}
          // The cursor stays in the text.
          onMouseDown={(e) => e.preventDefault()}
          onMouseEnter={() => setAt(i)}
          onClick={() => choose(item)}
          className="flex h-8 w-full items-center gap-2.5 rounded-(--radius-item) px-2 text-left text-fg aria-selected:bg-popover-hover"
        >
          {item.icon}
          <span className="min-w-0 flex-1 truncate">{item.label}</span>
          {item.hint && <span className="shrink-0 text-xs text-fg-tertiary">{item.hint}</span>}
        </button>
      ))}
    </div>
  );
}
