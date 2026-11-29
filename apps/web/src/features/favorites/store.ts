/**
 * Your starred pages, kept by the server for you alone, so that every browser and phone shows the
 * same ones.
 */
import { useEffect, useMemo } from "react";
import { put, remove, useRecords, useWrite } from "@/api/records";
import { useWorkspace } from "@/features/workspace/context";
import {
  browserFavorites,
  type Favorite,
  fields,
  forgetBrowserFavorites,
  listed,
  starring,
} from "./kinds";

export type { Favorite } from "./kinds";

/** The most writes the server takes at once. */
const AT_ONCE = 200;

function useRows() {
  const { me } = useWorkspace();
  return useRecords("favorite", { field: "user_id", value: me });
}

export function useFavorites(): Favorite[] {
  const { data } = useRows();
  return useMemo(() => listed(data ?? []), [data]);
}

/** Star it, or take the star away. */
export function useToggleFavorite() {
  const { me } = useWorkspace();
  const { data } = useRows();
  const { send } = useWrite();
  return (entry: Favorite) => {
    const row = starring(data ?? [], entry.id);
    send(row ? remove("favorite", row.id) : put("favorite", fields(me, entry, Date.now())));
  };
}

/** The workspaces whose browser favorites are on their way to the server. */
const handingOver = new Set<string>();

/** What this browser kept before the server did is handed to it, once. */
export function useHandOverBrowserFavorites() {
  const { id: ws, me } = useWorkspace();
  const { write } = useWrite();
  useEffect(() => {
    if (handingOver.has(ws)) return;
    const old = browserFavorites(ws).slice(0, AT_ONCE);
    if (old.length === 0) return;
    handingOver.add(ws);
    const at = Date.now();
    void write(...old.map((entry, i) => put("favorite", fields(me, entry, at + i)))).then(
      () => forgetBrowserFavorites(ws),
      // Kept for the next visit.
      () => {},
    );
  }, [ws, me, write]);
}
