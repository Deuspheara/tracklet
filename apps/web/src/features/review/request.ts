/** What a waiting request is about, for one line of the queue. */

import type { Approval } from "@/features/settings/agents/words";
import { t } from "@/i18n";

/** The words the server starts its summary with, and ours for the same tool. */
const VERBS: Record<string, [sent: string | undefined, said: string]> = {
  create_issue: ["Create an issue", t("review.verb.create_issue")],
  update_issue: ["Change", t("review.verb.update_issue")],
  comment: ["Comment on", t("review.verb.comment")],
  move_state: ["Move", t("review.verb.move_state")],
  relate_issues: ["Relate", t("review.verb.relate_issues")],
  unrelate_issues: ["Remove a relation of", t("review.verb.unrelate_issues")],
  create_label: ["Create a label", t("review.verb.create_label")],
  create_project: ["Create a project", t("review.verb.create_project")],
  update_project: ["Change a project", t("review.verb.update_project")],
  create_milestone: ["Create a milestone", t("review.verb.create_milestone")],
  update_milestone: ["Change a milestone", t("review.verb.update_milestone")],
  post_project_update: ["Post a project update", t("review.verb.post_project_update")],
  create_cycle: ["Create a cycle", t("review.verb.create_cycle")],
  update_cycle: ["Change a cycle", t("review.verb.update_cycle")],
  create_document: ["Create a document", t("review.verb.create_document")],
  update_document: ["Change a document", t("review.verb.update_document")],
  create_initiative: ["Create an initiative", t("review.verb.create_initiative")],
  update_initiative: ["Change an initiative", t("review.verb.update_initiative")],
  add_project_to_initiative: [
    "Add a project to an initiative",
    t("review.verb.add_project_to_initiative"),
  ],
  post_initiative_update: ["Post an initiative update", t("review.verb.post_initiative_update")],
  archive_issue: ["Archive", t("review.verb.archive_issue")],
  delete_issue: ["Delete", t("review.verb.delete_issue")],
  archive_document: ["Archive a document", t("review.verb.archive_document")],
  link_pr_to_issue: [undefined, t("review.verb.link_pr_to_issue")],
};

/** An issue as the server names it: `HBR-5 “title”`. */
const ISSUE = /^([A-Z][A-Z0-9]*-\d+) “(.*)”$/;

export type Request = {
  /** Our word for the action; none for a tool we do not know. */
  verb?: string;
  identifier?: string;
  /** The issue's or the new row's title, else the server's own first line. */
  title: string;
  /** The argument the title was taken from. */
  titled?: "title" | "name";
  /** The server's lines after the first. */
  rest: string;
};

export function request({ tool, summary, input, hidden }: Approval): Request {
  const [first = "", ...lines] = summary.split("\n");
  const rest = lines.join("\n");
  const known = VERBS[tool];
  if (!known || hidden) return { verb: known?.[1], title: first, rest };
  const restore = input?.restore === true;
  const sent = restore ? "Restore" : known[0];
  const verb = restore ? t("review.verb.restore") : known[1];
  // Only the server's exact shape is taken apart; anything else is shown as it came.
  const after = sent && first.startsWith(`${sent} `) ? first.slice(sent.length + 1) : "";
  const issue = input?.issue ? ISSUE.exec(after) : null;
  if (issue) return { verb, identifier: issue[1], title: issue[2] ?? "", rest };
  for (const titled of ["title", "name"] as const) {
    const title = input?.[titled];
    if (first === sent && typeof title === "string") return { verb, title, titled, rest };
  }
  return { verb, title: first === sent ? "" : first, rest };
}

/** The field a diff names, for the argument that asks for it. */
const COVERS: Record<string, string[]> = {
  body: ["comment"],
  state: ["state_id"],
  labels: ["label_ids"],
  add_labels: ["label_ids"],
  remove_labels: ["label_ids"],
  project: ["project_id", "milestone"],
  parent: ["parent_id"],
  cycle: ["cycle_id"],
};

/** The arguments that neither the row nor the before and after already say. */
export function others({ input, diff }: Approval, { titled }: Request): [string, string][] {
  const shown = new Set(diff?.map((change) => change.field));
  return Object.entries(input ?? {}).flatMap(([name, value]) => {
    const covered = (COVERS[name] ?? [name]).some((field) => shown.has(field));
    if (covered || value === null || ["issue", "restore", titled].includes(name)) return [];
    return [[name, typeof value === "string" ? value : JSON.stringify(value)]];
  });
}

/** Requests that ask for the very same thing share a key; a withheld one never does. */
export const sameAs = (a: Approval) =>
  a.hidden ? a.id : JSON.stringify([a.tool, a.summary, a.effect, a.requested_for, a.input, a.diff]);
