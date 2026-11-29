/**
 * The display options of the list on screen: what the address says, else what was last chosen
 * here, else the team's default, else the usual ones. On a saved view the view's own options
 * take the place of the last three.
 */
import { useLocation, useNavigate, useSearch } from "@tanstack/react-router";
import { createContext, useContext } from "react";
import { useRecords } from "@/api/records";
import { type Display, defaultDisplay, displaySchema, parseDisplay } from "./model";

const key = (path: string) => `tracklet.display:${path}`;

function remembered(path: string): Display | null {
  try {
    return parseDisplay(localStorage.getItem(key(path)));
  } catch {
    return null;
  }
}

function remember(path: string, display: Display | null) {
  try {
    if (display) localStorage.setItem(key(path), JSON.stringify(display));
    else localStorage.removeItem(key(path));
  } catch {
    // Without storage the choice lasts while the address keeps it.
  }
}

/** What was last chosen for the list at `path`, as a board. */
export const boardDisplay = (path: string): Display => ({
  ...(remembered(path) ?? defaultDisplay()),
  board: true,
});

/** The display options of the saved view on screen, if it is one. */
export const SavedDisplay = createContext<Display | null>(null);

export function useListDisplay(teamId?: string) {
  const saved = useContext(SavedDisplay);
  const search = useSearch({ strict: false }) as { display?: unknown };
  const path = useLocation({ select: (l) => l.pathname });
  const navigate = useNavigate();
  const team = useRecords(
    "team_display",
    teamId ? { field: "team_id", value: teamId } : undefined,
    { enabled: !!teamId },
  );
  const asked = search.display === undefined ? null : displaySchema.safeParse(search.display);
  const display =
    (asked?.success ? asked.data : null) ??
    saved ??
    remembered(path) ??
    parseDisplay(teamId ? team.data?.[0]?.display : null) ??
    defaultDisplay();
  const show = (next: Display | undefined) =>
    void navigate({
      to: ".",
      search: (current: Record<string, unknown>) => ({ ...current, display: next }),
      replace: true,
    });
  return {
    display,
    change: (patch: Partial<Display>) => {
      const next = { ...display, ...patch };
      // A view changes when it is saved, not as it is tried.
      if (!saved) remember(path, next);
      show(next);
    },
    /** Back to the team's default, or the usual options. */
    reset: () => {
      remember(path, null);
      show(undefined);
    },
  };
}
