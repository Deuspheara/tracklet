/** What a favorite is, as screens and the server's rows say it. Pure. */
import { z } from "zod";
import type { FavoriteRecord } from "@/api/records.gen";

/** In the order of the server's numbers (`FAVORITE_*`). */
const KINDS = ["view", "project", "initiative", "cycle", "issue", "team"] as const;
/** The number of the row that names the project a phone's bar shows: it stars nothing. */
const BAR = 6;

const favorite = z.object({
  kind: z.enum(KINDS),
  id: z.string(),
  /** What it was called when starred; shown when nothing newer is at hand. */
  label: z.string(),
});
export type Favorite = z.infer<typeof favorite>;

/** The starred things among your rows, in the order you added them. */
export function listed(rows: FavoriteRecord[]): Favorite[] {
  return [...rows]
    .sort((a, b) => a.created_at - b.created_at || a.id.localeCompare(b.id))
    .flatMap((row) => {
      const kind = KINDS[row.kind];
      // A kind a newer version added is not shown.
      return kind ? [{ kind, id: row.target_id, label: row.label }] : [];
    });
}

/** The row that stars `target`, if one does. */
export const starring = (rows: FavoriteRecord[], target: string) =>
  rows.find((row) => row.kind !== BAR && row.target_id === target);

export const fields = (me: string, entry: Favorite, at: number) => ({
  user_id: me,
  kind: KINDS.indexOf(entry.kind),
  target_id: entry.id,
  label: entry.label,
  created_at: at,
});

const key = (ws: string) => `tracklet.favorites:${ws}`;

/** What this browser kept before the server did. */
export function browserFavorites(ws: string): Favorite[] {
  try {
    const list = z.array(favorite).parse(JSON.parse(localStorage.getItem(key(ws)) ?? "[]"));
    return list.filter((entry) => z.uuid().safeParse(entry.id).success);
  } catch {
    // Nothing kept, or nothing anyone can read.
    return [];
  }
}

export function forgetBrowserFavorites(ws: string) {
  try {
    localStorage.removeItem(key(ws));
  } catch {
    // Without storage there is nothing to forget.
  }
}
