/** The lines of a description's change (TRK-209) with the numbers they had before and after. Pure. */
import type { DiffHunk } from "@/api/generated";

export interface NumberedLine {
  change: "kept" | "added" | "removed";
  text: string;
  /** In the version before; none for an added line. */
  old: number | null;
  /** In this version; none for a removed line. */
  new: number | null;
}

export function numberLines(hunk: DiffHunk): NumberedLine[] {
  let old = hunk.old_start;
  let now = hunk.new_start;
  return hunk.lines.map(({ change, text }) => {
    if (change === "added") return { change, text, old: null, new: now++ };
    if (change === "removed") return { change, text, old: old++, new: null };
    return { change: "kept", text, old: old++, new: now++ };
  });
}
