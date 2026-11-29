/** Dark, light or whatever the system says. Remembered per browser. */
import { useSyncExternalStore } from "react";

export type ThemeChoice = "dark" | "light" | "system";

const KEY = "tracklet.theme";
const listeners = new Set<() => void>();
const prefersDark = () => window.matchMedia?.("(prefers-color-scheme: dark)");

function stored(): ThemeChoice {
  try {
    const value = localStorage.getItem(KEY);
    if (value === "dark" || value === "light" || value === "system") return value;
  } catch {
    // Storage can be blocked; the default then applies.
  }
  return "dark";
}

let choice: ThemeChoice = "dark";

function apply() {
  const dark = choice === "dark" || (choice === "system" && (prefersDark()?.matches ?? true));
  document.documentElement.classList.toggle("dark", dark);
}

/** Call once before the first render. */
export function startTheme() {
  choice = stored();
  apply();
  prefersDark()?.addEventListener("change", apply);
}

/** What the page looks like now, whatever was chosen to get there. */
export const currentTheme = (): "dark" | "light" =>
  document.documentElement.classList.contains("dark") ? "dark" : "light";

export function setTheme(next: ThemeChoice) {
  choice = next;
  try {
    localStorage.setItem(KEY, next);
  } catch {
    // Kept for this visit only.
  }
  apply();
  for (const listener of listeners) listener();
}

export function useTheme(): ThemeChoice {
  return useSyncExternalStore(
    (listener) => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    () => choice,
  );
}
