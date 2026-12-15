/** The workspace every screen inside the shell works in. */
import { createContext, type ReactNode, useContext, useMemo } from "react";
import type { Directory, SessionInfo, WorkspaceRef } from "@/api/generated";
import { buildLookups, type Lookups, withReadableNames } from "./lookups";

export interface Workspace {
  id: string;
  slug: string;
  directory: Directory;
  lookups: Lookups;
  me: string;
  session: SessionInfo;
}

const Context = createContext<Workspace | null>(null);

export function WorkspaceProvider({
  current,
  directory,
  session,
  children,
}: {
  current: WorkspaceRef;
  directory: Directory;
  session: SessionInfo;
  children: ReactNode;
}) {
  const value = useMemo(
    () => ({
      id: current.id,
      slug: current.slug,
      directory: withReadableNames(directory),
      lookups: buildLookups(withReadableNames(directory)),
      me: directory.me.user_id,
      session,
    }),
    [current, directory, session],
  );
  return <Context value={value}>{children}</Context>;
}

/** The workspace when there is one: for pieces that also show where there is none. */
export const useOptionalWorkspace = (): Workspace | null => useContext(Context);

export function useWorkspace(): Workspace {
  const workspace = useContext(Context);
  if (!workspace) throw new Error("useWorkspace is used outside a workspace screen");
  return workspace;
}
