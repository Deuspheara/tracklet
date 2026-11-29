/** "List" or "Board", one of the display options. */
import { LayoutGrid, List } from "lucide-react";
import { useListDisplay } from "./display/use-display";

const CHOICES = [
  { board: false, label: "List", icon: <List size={14} /> },
  { board: true, label: "Board", icon: <LayoutGrid size={14} /> },
] as const;

export function ViewToggle({ teamId }: { teamId?: string }) {
  const { display, change } = useListDisplay(teamId);
  return (
    <fieldset className="flex h-7 items-center rounded-md border border-strong p-px">
      <legend className="sr-only">Layout</legend>
      {CHOICES.map((choice) => (
        <button
          key={choice.label}
          type="button"
          aria-pressed={display.board === choice.board}
          onClick={() => change({ board: choice.board })}
          className="flex h-full items-center gap-1.5 rounded-[5px] px-2 font-medium text-fg-tertiary aria-pressed:bg-control-active aria-pressed:text-fg"
        >
          {choice.icon}
          <span className="max-sm:sr-only">{choice.label}</span>
        </button>
      ))}
    </fieldset>
  );
}
