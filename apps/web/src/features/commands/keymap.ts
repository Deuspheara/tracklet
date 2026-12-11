/**
 * The desktop's keys in the two ways the web app writes them: for tinykeys and as keycaps.
 * Names and order of commands are the web's own; only the keys come from the desktop.
 */
import { t } from "@/i18n";
import { KEYMAP } from "./keymap.gen";

type Scope = keyof typeof KEYMAP;

const NAMED: Record<string, [bind: string, cap: string]> = {
  cmd: ["$mod", "⌘"],
  ctrl: ["Control", "Ctrl"],
  alt: ["Alt", "⌥"],
  shift: ["Shift", "⇧"],
  up: ["ArrowUp", "↑"],
  down: ["ArrowDown", "↓"],
  left: ["ArrowLeft", "←"],
  right: ["ArrowRight", "→"],
  enter: ["Enter", "↵"],
  space: ["Space", t("commands.key.space")],
  escape: ["Escape", t("commands.key.escape")],
  backspace: ["Backspace", "⌫"],
};

/** Where tinykeys needs other words than the rules below would give. */
const WRITTEN: Record<string, string> = {
  // By the letter, wherever the layout puts it.
  "cmd-k": "$mod+k",
  "shift-/": "Shift+?",
};

function stroke(written: string) {
  const parts = written.split("-");
  return parts
    .map((part) => {
      const named = NAMED[part];
      if (named) return named[0];
      if (parts.length === 1) return part;
      // With a modifier held, the physical key: Shift and Alt change what it types.
      if (/^[a-z]$/.test(part)) return `Key${part.toUpperCase()}`;
      return part === "." ? "Period" : part;
    })
    .join("+");
}

const toBind = (keys: string) => WRITTEN[keys] ?? keys.split(" ").map(stroke).join(" ");

const toCaps = (keys: string) =>
  keys.split(/[ -]/).map((part) => NAMED[part]?.[1] ?? part.toUpperCase());

/** What a command takes: every key that runs it, and the first as it is shown. */
export function shortcut<S extends Scope>(scope: S, action: keyof (typeof KEYMAP)[S]) {
  const all = KEYMAP[scope][action] as readonly string[];
  // `$mod` is Command or Control, so the Control twin of a Command key is not bound again.
  const keys = all.filter((k) => !(k.startsWith("ctrl-") && all.includes(`cmd-${k.slice(5)}`)));
  return { bind: keys.map(toBind), keys: toCaps(keys[0] as string) };
}

/** The first key that runs an action, for tinykeys. */
export const bindOf = <S extends Scope>(scope: S, action: keyof (typeof KEYMAP)[S]) =>
  shortcut(scope, action).bind[0] as string;

/** The keycaps of that key. */
export const capsOf = <S extends Scope>(scope: S, action: keyof (typeof KEYMAP)[S]) =>
  shortcut(scope, action).keys;
