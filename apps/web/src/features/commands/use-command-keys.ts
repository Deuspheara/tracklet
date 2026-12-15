/** Listens for the keys of the app's commands and of the screen's. */
import { useEffect, useEffectEvent } from "react";
import { tinykeys } from "tinykeys";
import { isDialogOpen, isSecondKey, isTyping } from "@/lib/keyboard";
import { screenCommands, useShownCommands } from "./store";
import type { Command } from "./types";

/** Whether `bind` may act now: a key someone could be writing with never does while they are. */
function allowed(bind: string, event: KeyboardEvent) {
  // Bold belongs to the writer: the sidebar's ⌘B steps aside while someone types.
  if (bind === "$mod+b") return !isTyping(event.target);
  if (bind.startsWith("$mod+")) return true;
  if (isTyping(event.target)) return false;
  // A sequence ends on a second key; a single key must not be one.
  return bind.includes(" ") || bind.includes("+") || !isSecondKey(event);
}

const bindsOf = (commands: Command[]) =>
  [...new Set(commands.flatMap((c) => c.bind ?? []))].sort().join("\n");

/** Bound while `binds` stays the same, so that a sequence under way is not forgotten. */
function useBound(binds: string, press: (bind: string, event: KeyboardEvent) => void) {
  const pressed = useEffectEvent(press);
  useEffect(
    () =>
      tinykeys(
        window,
        Object.fromEntries(
          binds
            .split("\n")
            .filter(Boolean)
            .map((bind) => [bind, (event: KeyboardEvent) => pressed(bind, event)]),
        ),
      ),
    [binds],
  );
}

export function useCommandKeys(app: Command[]) {
  const shown = useShownCommands();
  const press = (bind: string, event: KeyboardEvent) => {
    const command = [...screenCommands(), ...app].find((c) => c.bind?.includes(bind));
    if (!command || !allowed(bind, event)) return;
    if (!command.anytime && isDialogOpen()) return;
    event.preventDefault();
    command.run();
  };
  const everywhere = bindsOf(app);
  const fixed = new Set(everywhere.split("\n"));
  useBound(everywhere, press);
  // The screen's own keys come and go with it, apart from those of the app.
  useBound(
    bindsOf(shown)
      .split("\n")
      .filter((bind) => !fixed.has(bind))
      .join("\n"),
    press,
  );
}
