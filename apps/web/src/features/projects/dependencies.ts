/** Which projects wait on which, as the desktop judges it. Pure. */
import type { Project } from "@/api/generated";

export interface Dependency {
  project_id: string;
  /** The project that must finish first. */
  blocker_id: string;
}

/** Whether making `blocker` block `blocked` would make a project wait on itself. */
export function wouldLoop(all: Dependency[], blocker: string, blocked: string): boolean {
  const seen = new Set<string>();
  const next = [blocker];
  for (let at = next.pop(); at; at = next.pop()) {
    if (at === blocked) return true;
    if (seen.has(at)) continue;
    seen.add(at);
    next.push(...all.filter((d) => d.project_id === at).map((d) => d.blocker_id));
  }
  return false;
}

/**
 * Whether the dates break a dependency: the waiting project starts before its blocker is meant
 * to finish. A finished or canceled blocker holds nothing back.
 */
export function violated(
  blocker: Pick<Project, "status" | "target_on">,
  blocked: Pick<Project, "start_on">,
): boolean {
  const over = blocker.status === "completed" || blocker.status === "canceled";
  const { target_on: end } = blocker;
  const { start_on: start } = blocked;
  return !over && end != null && start != null && start < end;
}
