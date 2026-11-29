/** Where a sub-issue lands when it is moved. Pure. */

/**
 * The sibling `moved` goes in front of (`null`: last) when it is dropped on `over`, above or
 * below its middle. `undefined` when that leaves the order as it was.
 */
export function placeBefore(
  order: string[],
  moved: string,
  over: string,
  below: boolean,
): string | null | undefined {
  if (moved === over || !order.includes(over)) return undefined;
  const rest = order.filter((id) => id !== moved);
  const at = rest.indexOf(over) + (below ? 1 : 0);
  if (at === order.indexOf(moved)) return undefined;
  return rest[at] ?? null;
}
