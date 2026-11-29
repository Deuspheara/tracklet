/** The stable avatar colour of a name, the same as the desktop's. */
export function avatarColor(name: string): string {
  let hash = 7;
  for (const byte of new TextEncoder().encode(name)) {
    hash = (Math.imul(hash, 31) + byte) >>> 0;
  }
  return `hsl(${hash % 360} 55% 42%)`;
}
