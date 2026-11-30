/** The colours offered for labels, statuses and projects. */
export const COLORS = [
  "#eb5757",
  "#f2994a",
  "#f2c94c",
  "#4cb782",
  "#26b5ce",
  "#4ea7fc",
  "#5f64d5",
  "#bb87fc",
  "#e26d9e",
  "#95a2b3",
] as const;

/** One of the colours, the same one for the same name. */
export function colorFor(name: string): string {
  const sum = [...name].reduce((total, c) => total + (c.codePointAt(0) ?? 0), 0);
  return COLORS[sum % COLORS.length] ?? COLORS[0];
}
