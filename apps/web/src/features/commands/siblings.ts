/**
 * Stepping to the previous and next page of the same kind: the issues of the list you came from,
 * or the cycles, projects, views and initiatives beside the one on show.
 */

import { ChevronDown, ChevronUp } from "lucide-react";
import { t } from "@/i18n";
import { shortcut } from "./keymap";
import { useScreenCommands } from "./store";

/** The issues of the list last on screen, in its order. */
let order: string[] = [];

export function rememberOrder(identifiers: string[]) {
  order = identifiers;
}

/** The neighbours of `current` in `ids`, and where it stands. */
export function neighbours(ids: string[], current: string) {
  const at = ids.indexOf(current);
  if (at < 0) return null;
  return { previous: ids[at - 1], next: ids[at + 1], at: at + 1, of: ids.length };
}

export const orderAround = (identifier: string) => neighbours(order, identifier);

/** `⌥↑` and `⌥↓`. */
export function useSiblingCommands(found: ReturnType<typeof neighbours>, go: (id: string) => void) {
  const { previous, next } = found ?? {};
  useScreenCommands([
    ...(previous
      ? [
          {
            id: "previous",
            label: t("commands.previous"),
            icon: ChevronUp,
            ...shortcut("list", "tracklet::PrevSibling"),
            run: () => go(previous),
          },
        ]
      : []),
    ...(next
      ? [
          {
            id: "next",
            label: t("commands.next"),
            icon: ChevronDown,
            ...shortcut("list", "tracklet::NextSibling"),
            run: () => go(next),
          },
        ]
      : []),
  ]);
}
