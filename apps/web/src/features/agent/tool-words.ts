/** How a step the agent takes is said, while it happens and after. Pure. */
import { z } from "zod";
import type { ToolBlock } from "./api";

/** While it is done, then once it is. */
const WORDS: Record<string, [string, string]> = {
  search_issues: ["Searching issues", "Searched issues"],
  get_issue: ["Reading an issue", "Read an issue"],
  list_teams: ["Looking at teams", "Looked at teams"],
  list_labels: ["Looking at labels", "Looked at labels"],
  list_members: ["Looking at members", "Looked at members"],
  list_projects: ["Looking at projects", "Looked at projects"],
  list_project_updates: ["Reading project updates", "Read project updates"],
  list_cycles: ["Looking at cycles", "Looked at cycles"],
  list_initiatives: ["Looking at initiatives", "Looked at initiatives"],
  list_initiative_updates: ["Reading initiative updates", "Read initiative updates"],
  list_views: ["Looking at views", "Looked at views"],
  list_dashboards: ["Looking at dashboards", "Looked at dashboards"],
  list_documents: ["Looking at documents", "Looked at documents"],
  get_document: ["Reading a document", "Read a document"],
  get_pull_request: ["Reading a pull request", "Read a pull request"],
  link_pr_to_issue: ["Linking a pull request", "Linked a pull request"],
  create_issue: ["Creating an issue", "Created an issue"],
  update_issue: ["Changing an issue", "Changed an issue"],
  move_state: ["Moving an issue", "Moved an issue"],
  comment: ["Commenting", "Commented"],
};

const fields = z.record(z.string(), z.unknown());

/** A tool without words of its own is named by its name. */
const plain = (name: string) => {
  const words = name.replaceAll("_", " ");
  return words.charAt(0).toUpperCase() + words.slice(1);
};

export const callingWords = (name: string) => WORDS[name]?.[0] ?? plain(name);

const NOT_DONE: Record<string, string> = {
  waiting: "Waiting for your approval",
  rejected: "You declined this",
  expired: "Nobody approved this in time",
  refused: "Refused",
  failed: "Did not work",
  undone: "Undone",
};

/** The one line a step is listed with. */
export function stepWords(step: ToolBlock): string {
  if (NOT_DONE[step.status]) {
    return `${plain(step.name)}: ${NOT_DONE[step.status]?.toLowerCase()}`;
  }
  if (step.status !== "done") return callingWords(step.name);
  const done = WORDS[step.name]?.[1] ?? plain(step.name);
  const input = fields.safeParse(step.input);
  const about = input.success
    ? (input.data.query ?? input.data.issue ?? input.data.pull_request ?? input.data.title)
    : undefined;
  const result = fields.safeParse(step.result);
  const total = result.success ? result.data.total : undefined;
  return [
    done,
    typeof about === "string" && about ? `“${about}”` : null,
    typeof total === "number" ? `· ${total} found` : null,
  ]
    .filter(Boolean)
    .join(" ");
}
