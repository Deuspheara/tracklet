/** Where the board's keyboard cursor goes, as on the desktop. Pure. */
export interface Place {
  column: number;
  row: number;
}

/**
 * From `at` over columns holding `lengths` cards: rows stop at the ends, empty columns are
 * skipped, and without a place the first card is taken.
 */
export function stepCursor(
  lengths: number[],
  at: Place | null,
  across: number,
  down: number,
): Place | null {
  if (!at) {
    const column = lengths.findIndex((n) => n > 0);
    return column < 0 ? null : { column, row: 0 };
  }
  if (across === 0) {
    const last = (lengths[at.column] ?? 1) - 1;
    return { column: at.column, row: Math.min(last, Math.max(0, at.row + down)) };
  }
  for (let column = at.column + across; lengths[column] !== undefined; column += across) {
    const length = lengths[column] ?? 0;
    if (length > 0) return { column, row: Math.min(at.row, length - 1) };
  }
  return at;
}

/** How many of the cards, by their middles from top to bottom, lie above the pointer. */
export const dropIndex = (middles: number[], pointer: number) =>
  middles.filter((middle) => middle < pointer).length;
