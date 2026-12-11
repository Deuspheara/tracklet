/**
 * Initiatives: goals above projects, which may sit under one another. How they nest and how far
 * along they are, as the desktop works it out. Pure.
 */

import type { Progress } from "@/api/generated";
import { t } from "@/i18n";

/** `initiative.status`, in the order lists and menus show them. */
export const STATUSES: { stored: number; label: string; kind: number }[] = [
  { stored: 1, label: t("initiatives.status.active"), kind: 2 },
  { stored: 0, label: t("initiatives.status.planned"), kind: 1 },
  { stored: 3, label: t("initiatives.status.proposed"), kind: 0 },
  { stored: 2, label: t("initiatives.status.completed"), kind: 3 },
  { stored: 4, label: t("initiatives.status.canceled"), kind: 4 },
];

export const statusOf = (stored: number) =>
  STATUSES.find((s) => s.stored === stored) ?? {
    stored: 0,
    label: t("initiatives.status.planned"),
    kind: 1,
  };

/** Most levels of initiatives, one under the other; the server refuses more. */
export const MAX_DEPTH = 5;

export interface Node {
  id: string;
  parent: string | null;
}

/** The initiative and every one under it, nearest first. Stops at any it has seen. */
export function family(nodes: Node[], id: string): string[] {
  const all = [id];
  for (let at = 0; at < all.length; at++) {
    for (const n of nodes) {
      if (n.parent === all[at] && !all.includes(n.id)) all.push(n.id);
    }
  }
  return all;
}

/** The initiatives above one, its parent first. */
export function ancestors(nodes: Node[], id: string): string[] {
  const parent = (of: string) => nodes.find((n) => n.id === of)?.parent ?? null;
  const up: string[] = [];
  for (let at = parent(id); at && at !== id && !up.includes(at); at = parent(at)) up.push(at);
  return up;
}

/** Whether `child` may be put under `parent`: no loop, and no deeper than allowed. */
export function canNest(nodes: Node[], child: string, parent: string): boolean {
  const below = family(nodes, child);
  if (below.includes(parent)) return false;
  const height = Math.max(...below.map((member) => ancestors(nodes, member).indexOf(child) + 1));
  return 1 + ancestors(nodes, parent).length + 1 + height <= MAX_DEPTH;
}

/** The nodes as an outline: each followed by those under it, with their depth. */
export function outline<T extends Node>(nodes: T[]): { depth: number; node: T }[] {
  const listed = new Set(nodes.map((n) => n.id));
  const out: { depth: number; node: T }[] = [];
  const seen = new Set<string>();
  const add = (node: T, depth: number) => {
    if (seen.has(node.id)) return;
    seen.add(node.id);
    out.push({ depth, node });
    for (const child of nodes) if (child.parent === node.id) add(child, depth + 1);
  };
  for (const node of nodes) if (!node.parent || !listed.has(node.parent)) add(node, 0);
  // A loop two people made while apart still shows.
  for (const node of nodes) add(node, 0);
  return out;
}

/** The issues of several projects counted together. */
export const rollUp = (progress: Progress[]): Progress =>
  progress.reduce((sum, p) => ({ total: sum.total + p.total, done: sum.done + p.done }), {
    total: 0,
    done: 0,
  });
