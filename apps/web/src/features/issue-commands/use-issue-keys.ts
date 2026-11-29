/** The desktop's keys for issues, acting on whatever is in front of you. */
import { useEffect, useEffectEvent } from "react";
import { tinykeys } from "tinykeys";
import { screenCommands } from "@/features/commands/store";
import { isDialogOpen, isSecondKey, isTyping } from "@/lib/keyboard";
import { useIssueCommands } from "./commands";
import { currentSubject } from "./subject";
import type { Subject } from "./types";

type Bound = string | ((subject: Subject) => string);

/** Single keys: never while writing, nor as the second of a sequence such as G then P. */
const BARE: Record<string, Bound> = {
  s: "status",
  p: "priority",
  a: "assignee",
  i: "assign-me",
  l: "labels",
  d: "due",
  r: "relation",
  "Shift+KeyC": "sub-issue",
  "Shift+KeyE": "estimate",
  // On a list E archives; on an issue's page it sets the estimate.
  e: (subject) => (subject.place === "list" ? "archive" : "estimate"),
};
const HELD: Record<string, Bound> = {
  "$mod+Shift+KeyD": "duplicate",
  "$mod+Backspace": "delete",
};
/** Copying also works while writing. */
const COPYING: Record<string, Bound> = {
  "$mod+Shift+KeyC": "copy-id",
  "$mod+Shift+Period": "copy-branch",
  "$mod+Alt+KeyL": "copy-link",
};

export function useIssueKeys() {
  const commands = useIssueCommands();
  const press = useEffectEvent((event: KeyboardEvent, key: string, bound: Bound) => {
    const subject = currentSubject();
    // A key the screen has taken for itself is the screen's.
    if (!subject || screenCommands().some((c) => c.bind?.includes(key))) return;
    const id = typeof bound === "function" ? bound(subject) : bound;
    const command = commands(subject).find((c) => c.id === id);
    if (!command) return;
    event.preventDefault();
    if (command.pick && subject.inline?.(command.pick)) return;
    command.run();
  });

  useEffect(() => {
    const bind = (keys: Record<string, Bound>, allowed: (event: KeyboardEvent) => boolean) =>
      Object.fromEntries(
        Object.entries(keys).map(([key, bound]) => [
          key,
          (event: KeyboardEvent) => {
            if (!isDialogOpen() && allowed(event)) press(event, key, bound);
          },
        ]),
      );
    const away = (event: KeyboardEvent) => !isTyping(event.target);
    return tinykeys(window, {
      ...bind(BARE, (event) => away(event) && !isSecondKey(event)),
      ...bind(HELD, away),
      ...bind(COPYING, () => true),
    });
  }, []);
}
