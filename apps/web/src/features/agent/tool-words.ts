/** How a step the agent takes is said, while it happens and after. Pure. */
import { z } from "zod";
import { type Key, t } from "@/i18n";
import type { ToolBlock } from "./api";

/** While it is done, once it is, and the tool's name. */
const words = (doing: string, done: string, name: string) => ({ doing, done, name });

const WORDS: Record<string, ReturnType<typeof words>> = {
  search_issues: words(
    t("agent.tool.searchIssues.doing"),
    t("agent.tool.searchIssues.done"),
    t("agent.tool.searchIssues.name"),
  ),
  get_issue: words(
    t("agent.tool.getIssue.doing"),
    t("agent.tool.getIssue.done"),
    t("agent.tool.getIssue.name"),
  ),
  list_teams: words(
    t("agent.tool.listTeams.doing"),
    t("agent.tool.listTeams.done"),
    t("agent.tool.listTeams.name"),
  ),
  list_labels: words(
    t("agent.tool.listLabels.doing"),
    t("agent.tool.listLabels.done"),
    t("agent.tool.listLabels.name"),
  ),
  list_members: words(
    t("agent.tool.listMembers.doing"),
    t("agent.tool.listMembers.done"),
    t("agent.tool.listMembers.name"),
  ),
  list_projects: words(
    t("agent.tool.listProjects.doing"),
    t("agent.tool.listProjects.done"),
    t("agent.tool.listProjects.name"),
  ),
  list_project_updates: words(
    t("agent.tool.listProjectUpdates.doing"),
    t("agent.tool.listProjectUpdates.done"),
    t("agent.tool.listProjectUpdates.name"),
  ),
  list_cycles: words(
    t("agent.tool.listCycles.doing"),
    t("agent.tool.listCycles.done"),
    t("agent.tool.listCycles.name"),
  ),
  list_initiatives: words(
    t("agent.tool.listInitiatives.doing"),
    t("agent.tool.listInitiatives.done"),
    t("agent.tool.listInitiatives.name"),
  ),
  list_initiative_updates: words(
    t("agent.tool.listInitiativeUpdates.doing"),
    t("agent.tool.listInitiativeUpdates.done"),
    t("agent.tool.listInitiativeUpdates.name"),
  ),
  list_views: words(
    t("agent.tool.listViews.doing"),
    t("agent.tool.listViews.done"),
    t("agent.tool.listViews.name"),
  ),
  list_dashboards: words(
    t("agent.tool.listDashboards.doing"),
    t("agent.tool.listDashboards.done"),
    t("agent.tool.listDashboards.name"),
  ),
  dashboard_options: words(
    t("agent.tool.dashboardOptions.doing"),
    t("agent.tool.dashboardOptions.done"),
    t("agent.tool.dashboardOptions.name"),
  ),
  list_documents: words(
    t("agent.tool.listDocuments.doing"),
    t("agent.tool.listDocuments.done"),
    t("agent.tool.listDocuments.name"),
  ),
  get_document: words(
    t("agent.tool.getDocument.doing"),
    t("agent.tool.getDocument.done"),
    t("agent.tool.getDocument.name"),
  ),
  get_pull_request: words(
    t("agent.tool.getPullRequest.doing"),
    t("agent.tool.getPullRequest.done"),
    t("agent.tool.getPullRequest.name"),
  ),
  link_pr_to_issue: words(
    t("agent.tool.linkPr.doing"),
    t("agent.tool.linkPr.done"),
    t("agent.tool.linkPr.name"),
  ),
  create_issue: words(
    t("agent.tool.createIssue.doing"),
    t("agent.tool.createIssue.done"),
    t("agent.tool.createIssue.name"),
  ),
  update_issue: words(
    t("agent.tool.updateIssue.doing"),
    t("agent.tool.updateIssue.done"),
    t("agent.tool.updateIssue.name"),
  ),
  move_state: words(
    t("agent.tool.moveState.doing"),
    t("agent.tool.moveState.done"),
    t("agent.tool.moveState.name"),
  ),
  comment: words(
    t("agent.tool.comment.doing"),
    t("agent.tool.comment.done"),
    t("agent.tool.comment.name"),
  ),
};

const fields = z.record(z.string(), z.unknown());

/** A tool without words of its own is named by its name. */
const plain = (name: string) => {
  const said = name.replaceAll("_", " ");
  return WORDS[name]?.name ?? said.charAt(0).toUpperCase() + said.slice(1);
};

export const callingWords = (name: string) => WORDS[name]?.doing ?? plain(name);

const NOT_DONE: Record<string, Key> = {
  waiting: "agent.step.waiting",
  rejected: "agent.step.rejected",
  expired: "agent.step.expired",
  refused: "agent.step.refused",
  failed: "agent.step.failed",
  undone: "agent.step.undone",
};

/** The one line a step is listed with. */
export function stepWords(step: ToolBlock): string {
  const notDone = NOT_DONE[step.status];
  if (notDone) return t(notDone, { tool: plain(step.name) });
  if (step.status !== "done") return callingWords(step.name);
  const done = WORDS[step.name]?.done ?? plain(step.name);
  const input = fields.safeParse(step.input);
  const about = input.success
    ? (input.data.query ?? input.data.issue ?? input.data.pull_request ?? input.data.title)
    : undefined;
  const result = fields.safeParse(step.result);
  const total = result.success ? result.data.total : undefined;
  return [
    done,
    typeof about === "string" && about ? t("agent.step.about", { text: about }) : null,
    typeof total === "number" ? t("agent.step.found", { count: total }) : null,
  ]
    .filter(Boolean)
    .join(" ");
}
