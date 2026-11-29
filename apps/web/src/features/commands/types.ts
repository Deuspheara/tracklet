import type { LucideIcon } from "lucide-react";

/** Something the app can be told to do, from the keyboard or the command menu. */
export interface Command {
  id: string;
  label: string;
  icon?: LucideIcon;
  /** Keys in tinykeys's words, any of which runs it: `g i`, `$mod+k`. */
  bind?: string[];
  /** The keys as the command menu writes them. */
  keys?: string[];
  /** Runs even while a dialog is open. */
  anytime?: boolean;
  /** Bound to keys, and not listed in the command menu. */
  hidden?: boolean;
  run: () => void;
}
