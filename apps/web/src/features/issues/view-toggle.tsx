/** "List" or "Board", the first of the display options. */

import { LayoutGrid, List } from "lucide-react";
import { t } from "@/i18n";
import { useListDisplay } from "./display/use-display";

const CHOICES = [
  { board: false, label: t("view.list"), icon: <List size={14} /> },
  { board: true, label: t("view.board"), icon: <LayoutGrid size={14} /> },
] as const;

export function ViewToggle({ teamId }: { teamId?: string }) {
  const { display, change } = useListDisplay(teamId);
  return (
    <fieldset className="grid grid-cols-2 gap-1">
      <legend className="sr-only">{t("view.layout")}</legend>
      {CHOICES.map((choice) => (
        <button
          key={choice.label}
          type="button"
          aria-pressed={display.board === choice.board}
          onClick={() => change({ board: choice.board })}
          className="ui-button flex h-8 items-center justify-center gap-1.5 rounded-full font-medium text-fg-tertiary hover:bg-row-hover aria-pressed:bg-control-active aria-pressed:text-fg"
        >
          {choice.icon}
          {choice.label}
        </button>
      ))}
    </fieldset>
  );
}
