/** What a tool answered, read for showing: which card fits it. Pure. */
import { z } from "zod";

const named = z.union([z.string(), z.object({ name: z.string(), kind: z.number().optional() })]);

const issue = z.object({
  identifier: z.string(),
  title: z.string(),
  state: named.nullish(),
  status: z.string().nullish(),
  priority: z.number().nullish(),
  assignee: z.string().nullish(),
  project: z.string().nullish(),
  labels: z.array(z.string()).nullish(),
  description: z.string().nullish(),
});

const project = z.object({
  name: z.string(),
  status: z.string().nullish(),
  done: z.number().nullish(),
  issues: z.number().nullish(),
});

const entry = z.object({
  name: z.string().nullish(),
  title: z.string().nullish(),
  key: z.string().nullish(),
});

export type Issue = z.infer<typeof issue>;

export type Card =
  | { kind: "issues"; issues: Issue[]; total: number }
  | { kind: "issue"; issue: Issue }
  | { kind: "projects"; projects: z.infer<typeof project>[] }
  | { kind: "names"; names: string[] };

export const stateName = (of: Issue) =>
  typeof of.state === "string" ? of.state : (of.state?.name ?? of.status ?? null);

/** The kind of the state, where the answer says it; read from its name where it does not. */
export function stateKind(of: Issue): number {
  if (typeof of.state === "object" && of.state?.kind !== undefined) return of.state.kind;
  const name = stateName(of)?.toLowerCase() ?? "";
  if (name.includes("backlog")) return 0;
  if (name.includes("progress") || name.includes("review")) return 2;
  if (name.includes("done")) return 3;
  if (name.includes("cancel") || name.includes("duplicate")) return 4;
  return 1;
}

const fields = z.record(z.string(), z.unknown());
const LISTS = ["teams", "labels", "cycles", "initiatives", "documents", "views", "dashboards"];

/** The card that shows `result`, or none for what only needs saying. */
export function cardOf(result: unknown): Card | null {
  const record = fields.safeParse(result);
  if (!record.success) return null;
  const answer = record.data;
  const issues = z.array(issue).safeParse(answer.issues);
  if (issues.success) {
    const total = typeof answer.total === "number" ? answer.total : issues.data.length;
    return { kind: "issues", issues: issues.data, total };
  }
  const one = issue.safeParse(answer.issue ?? answer);
  if (one.success) return { kind: "issue", issue: one.data };
  const projects = z.array(project).safeParse(answer.projects);
  if (projects.success) return { kind: "projects", projects: projects.data };
  for (const key of LISTS) {
    const list = z.array(entry).safeParse(answer[key]);
    if (!list.success) continue;
    const names = list.data.flatMap((e) => e.name || e.title || e.key || []);
    return names.length ? { kind: "names", names } : null;
  }
  return null;
}
