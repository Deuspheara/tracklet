/** Which issues of a list are ticked. Pure. */

export type Selection = ReadonlySet<string>;

export function toggle(selection: Selection, id: string): Selection {
  const next = new Set(selection);
  if (!next.delete(id)) next.add(id);
  return next;
}

/** Tick everything from `from` to `to` in the order shown, as a Shift-click does. */
export function extend(
  selection: Selection,
  order: string[],
  from: string | null,
  to: string,
): Selection {
  const end = order.indexOf(to);
  const start = from ? order.indexOf(from) : -1;
  if (end < 0) return selection;
  if (start < 0) return toggle(selection, to);
  const [low, high] = start < end ? [start, end] : [end, start];
  return new Set([...selection, ...order.slice(low, high + 1)]);
}

/** Moving the cursor from `from` to `to` with Shift: the ticks follow, and are taken back on
 * the way back. */
export function stretch(selection: Selection, from: string, to: string): Selection {
  const next = new Set(selection);
  if (next.has(from) && next.has(to)) next.delete(from);
  else for (const id of [from, to]) next.add(id);
  return next;
}
