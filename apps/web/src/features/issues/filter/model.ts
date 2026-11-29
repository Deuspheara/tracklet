/**
 * A list's filter, in the JSON that saved views store and the desktop reads: clauses
 * (`field operator values`) and nested groups, matching all or any of them. Pure.
 */
import { z } from "zod";

export const FIELD_KEYS = [
  "status",
  "assignee",
  "creator",
  "priority",
  "label",
  "project",
  "cycle",
  "due",
  "time_in_status",
  "triage",
  "estimate",
  "milestone",
  "delegate",
  "subscriber",
  "relation",
  "links",
  "created",
  "completed",
  "title",
  "team",
] as const;
export type FieldKey = (typeof FIELD_KEYS)[number];

const OPS = ["is", "is_not", "any", "all", "none"] as const;
export type Op = (typeof OPS)[number];

/** An id, "me" or "none"; a number; or a word or typed text. */
export type Value = string | number | { t: string };

export interface Clause {
  f: FieldKey;
  o: Op;
  v: Value[];
}

export interface Filter {
  clauses: Clause[];
  /** Match any of the clauses and groups rather than all of them. */
  any: boolean;
  groups: Filter[];
}

/** How deep groups may nest below the filter itself. */
export const GROUP_DEPTH = 3;

export const emptyFilter = (): Filter => ({ clauses: [], any: false, groups: [] });

const value = z.union([z.number().int(), z.string(), z.object({ t: z.string() })]);
const clause = z.object({ f: z.enum(FIELD_KEYS), o: z.enum(OPS), v: z.array(value) });

const stored = z.looseObject({
  clauses: z.array(z.unknown()).catch([]),
  any: z.boolean().catch(false),
  groups: z.array(z.unknown()).catch([]),
  // Old views kept one value per property.
  kinds: z.array(z.number()).catch([]),
  assignee: z.string().nullish().catch(null),
  unassigned: z.boolean().catch(false),
  label: z.string().nullish().catch(null),
  priority: z.number().nullish().catch(null),
  project: z.string().nullish().catch(null),
  cycle: z.string().nullish().catch(null),
  overdue: z.boolean().catch(false),
  text: z.string().catch(""),
});

function legacy(old: z.infer<typeof stored>): Clause[] {
  const found: [FieldKey, Value[]][] = [
    ["status", old.kinds],
    ["assignee", old.unassigned ? ["none"] : []],
    ["assignee", old.assignee ? [old.assignee] : []],
    ["label", old.label ? [old.label] : []],
    ["priority", old.priority == null ? [] : [old.priority]],
    ["project", old.project ? [old.project] : []],
    ["cycle", old.cycle ? [old.cycle] : []],
    ["due", old.overdue ? [{ t: "overdue" }] : []],
    ["title", old.text ? [{ t: old.text }] : []],
  ];
  return found.filter(([, v]) => v.length > 0).map(([f, v]) => ({ f, o: "is", v }));
}

/** Whatever is stored, as a filter. What cannot be read is left out. */
export function parseFilter(raw: unknown, depth = 0): Filter {
  const read = stored.safeParse(raw);
  if (!read.success) return emptyFilter();
  const clauses = read.data.clauses.flatMap((c) => {
    const one = clause.safeParse(c);
    return one.success ? [one.data] : [];
  });
  return {
    clauses: [...legacy(read.data), ...clauses],
    any: read.data.any,
    groups: depth < GROUP_DEPTH ? read.data.groups.map((g) => parseFilter(g, depth + 1)) : [],
  };
}

export const sameValue = (a: Value, b: Value) => JSON.stringify(a) === JSON.stringify(b);

/** Whether it narrows nothing. */
export const isEmpty = (filter: Filter): boolean =>
  filter.clauses.every((c) => c.v.length === 0) && filter.groups.every(isEmpty);

/** The filter with the group at `path` (the filter itself for `[]`) replaced by `change` of it. */
export function inGroup(filter: Filter, path: number[], change: (group: Filter) => Filter): Filter {
  const [first, ...rest] = path;
  if (first === undefined) return change(filter);
  return {
    ...filter,
    groups: filter.groups.map((g, i) => (i === first ? inGroup(g, rest, change) : g)),
  };
}

/** Add the value to the group's clause on that field, or take it out; an emptied clause goes. */
export function toggleValue(group: Filter, field: FieldKey, picked: Value): Filter {
  const at = group.clauses.findIndex((c) => c.f === field);
  const found = group.clauses[at];
  if (!found) {
    const op: Op = field === "label" ? "any" : "is";
    return { ...group, clauses: [...group.clauses, { f: field, o: op, v: [picked] }] };
  }
  const had = found.v.some((v) => sameValue(v, picked));
  const v = had ? found.v.filter((v) => !sameValue(v, picked)) : [...found.v, picked];
  const clauses = group.clauses.flatMap((c, i) => (i !== at ? [c] : v.length ? [{ ...c, v }] : []));
  return { ...group, clauses };
}

/** Replace clause `index` of the group, or remove it. */
export const setClause = (group: Filter, index: number, next: Clause | null): Filter => ({
  ...group,
  clauses: group.clauses.flatMap((c, i) => (i !== index ? [c] : next ? [next] : [])),
});

/** A new group matches any of what is put in it: "all of" is what the level above already does. */
export const addGroup = (group: Filter): Filter => ({
  ...group,
  groups: [...group.groups, { ...emptyFilter(), any: true }],
});

export const removeGroup = (group: Filter, index: number): Filter => ({
  ...group,
  groups: group.groups.filter((_, i) => i !== index),
});
