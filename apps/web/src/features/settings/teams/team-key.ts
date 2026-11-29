/** The key offered for a team's name: the first letters of its words, or of its one word. */
export function suggestKey(name: string): string {
  const words = name.toUpperCase().match(/[A-Z0-9]+/g) ?? [];
  const initials = words.map((w) => w[0]).join("");
  return (words.length > 1 ? initials : (words[0] ?? "")).slice(0, 3);
}
