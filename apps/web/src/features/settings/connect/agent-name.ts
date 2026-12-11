/**
 * Naming an agent (TRK-201): the server takes 1 to 60 characters once trimmed, and lets two
 * agents share a name, so the page suggests one nobody uses yet, as the desktop's does. Pure.
 */

import { t } from "@/i18n";

/** The longest name the server takes. */
export const AGENT_NAME_MAX = 60;

/** `base`, else `base 2`, `base 3`… : the first that is not in `taken`, ignoring case. */
export function freeName(base: string, taken: Iterable<string>): string {
  const used = new Set([...taken].map((n) => n.trim().toLowerCase()));
  if (!used.has(base.toLowerCase())) return base;
  for (let i = 2; ; i++) {
    const name = `${base} ${i}`;
    if (!used.has(name.toLowerCase())) return name;
  }
}

/** Why the server would refuse `name`, or null. */
export function nameProblem(name: string): string | null {
  const trimmed = name.trim();
  if (!trimmed) return t("connect.name.empty");
  if (trimmed.length > AGENT_NAME_MAX) return t("connect.name.long", { count: AGENT_NAME_MAX });
  return null;
}
