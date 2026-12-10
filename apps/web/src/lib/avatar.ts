/** What a person or project looks like: the choices, their defaults, the colours drawn from a hex. */

/** In the picker's order, left to right. */
export const CHARACTERS = ["cat", "blob", "peach", "sprout", "robot", "ghost"] as const;
export const FACES = ["wink", "smile", "happy", "owl", "visor", "wow"] as const;
export const PROJECT_ICONS = [
  "device-mobile",
  "bug",
  "rocket-launch",
  "globe",
  "palette",
  "hard-drives",
  "lightbulb",
  "image",
  "lock",
  "chat-circle",
  "megaphone",
  "star",
] as const;

export type Character = (typeof CHARACTERS)[number];
export type Face = (typeof FACES)[number];
export type ProjectIconName = (typeof PROJECT_ICONS)[number];

export interface AvatarChoice {
  character: Character;
  face: Face;
}

/**
 * The last 4 bytes of an id as a big-endian number, as the server and the Mac app read it. Not the
 * first ones: a UUIDv7 opens with the time, so things made together would look alike.
 */
function tail(id: string): number {
  return Number.parseInt(id.replaceAll("-", "").slice(-8), 16) || 0;
}

/** Whom no one has chosen for: the same pick on every device. Agents are always robots. */
export function defaultAvatar(userId: string, isAgent = false): AvatarChoice {
  const n = tail(userId);
  return {
    character: isAgent ? "robot" : (CHARACTERS[n % 6] ?? "cat"),
    face: FACES[Math.floor(n / 6) % 6] ?? "smile",
  };
}

export const defaultProjectIcon = (projectId: string): ProjectIconName =>
  PROJECT_ICONS[tail(projectId) % 12] ?? "star";

export const isCharacter = (v: unknown): v is Character => CHARACTERS.includes(v as Character);
export const isFace = (v: unknown): v is Face => FACES.includes(v as Face);
export const isProjectIcon = (v: unknown): v is ProjectIconName =>
  PROJECT_ICONS.includes(v as ProjectIconName);

/** Hue (0-360) and whether the colour is a grey, from `#rrggbb`. */
export function hueOf(hex: string): { hue: number; grey: boolean } {
  const m = /^#?([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i.exec(hex.trim());
  if (!m) return { hue: 245, grey: false };
  const [r, g, b] = [m[1], m[2], m[3]].map((x) => Number.parseInt(x ?? "0", 16) / 255) as [
    number,
    number,
    number,
  ];
  const max = Math.max(r, g, b);
  const d = max - Math.min(r, g, b);
  if (d < 0.08) return { hue: 220, grey: true };
  const h = max === r ? ((g - b) / d) % 6 : max === g ? (b - r) / d + 2 : (r - g) / d + 4;
  return { hue: Math.round((h * 60 + 360) % 360), grey: false };
}

/** The tile behind a character and the colour of its body. */
export function avatarTones(color: string) {
  const { hue, grey } = hueOf(color);
  const s = grey ? 8 : 1;
  return {
    tile: `hsl(${hue} ${80 * s}% 88%)`,
    body: `hsl(${hue} ${72 * s}% 62%)`,
  };
}

/** The gradient of a project's tile. */
export function projectTones(color: string) {
  const { hue, grey } = hueOf(color);
  const s = grey ? 0.1 : 1;
  return `linear-gradient(145deg, hsl(${hue} ${78 * s}% 63%), hsl(${(hue + 18) % 360} ${70 * s}% 48%))`;
}

function hslToHex(h: number, s: number, l: number): string {
  const a = (s / 100) * Math.min(l / 100, 1 - l / 100);
  const f = (n: number) => {
    const k = (n + h / 30) % 12;
    const c = l / 100 - a * Math.max(-1, Math.min(k - 3, 9 - k, 1));
    return Math.round(c * 255)
      .toString(16)
      .padStart(2, "0");
  };
  return `#${f(0)}${f(8)}${f(4)}`;
}

/** The nine colours of the pickers. */
export const SWATCHES = [215, 250, 285, 330, 15, 45, 100, 165, 195].map((h) => hslToHex(h, 70, 55));
