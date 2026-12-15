/** What any screen may ask the shell to do: open a dialog or fold the sidebar. */
import { createContext, useContext } from "react";
import type { DraftData } from "@/features/drafts/model";

/** Values a new issue starts with, from where it was asked for. */
export interface IssueDraft {
  teamId?: string;
  stateId?: string;
  projectId?: string;
  parentId?: string;
  priority?: number;
  assigneeId?: string;
  labelIds?: string[];
  cycleId?: string;
  /** Open on the list of templates. */
  template?: boolean;
  /** A saved draft being taken up again. */
  saved?: { id: string; data: DraftData };
}

export interface Shell {
  createIssue(draft?: IssueDraft): void;
  openPalette(): void;
  openHelp(): void;
  toggleSidebar(): void;
  sidebarOpen: boolean;
  /** The rail is on screen, and holds the sidebar's buttons: they are not repeated. */
  railed: boolean;
}

export const ShellContext = createContext<Shell | null>(null);

export function useShell(): Shell {
  const shell = useContext(ShellContext);
  if (!shell) throw new Error("useShell is used outside the shell");
  return shell;
}
