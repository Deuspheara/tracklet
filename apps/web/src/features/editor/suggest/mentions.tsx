/** The `@` menu: people of the workspace, and issues found by their words. */

import type { QueryClient } from "@tanstack/react-query";
import { listIssuesOptions } from "@/api/generated/@tanstack/react-query.gen";
import { Avatar } from "@/components/tracklet/avatar";
import { StatusIcon } from "@/components/tracklet/status-icon";
import type { Workspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { isMember } from "@/lib/roles";
import type { Command } from "./extension";

const PEOPLE = 6;
const ISSUES = 5;

/** Writes `text` as a mention of `target` (`u:<id>` or `i:<id>`), then a space to type on. */
const mention = (text: string, target: string): Command["run"] => {
  return (editor, range) => {
    editor
      .chain()
      .focus()
      .insertContentAt(range, [
        { type: "text", text, marks: [{ type: "mention", attrs: { target } }] },
        { type: "text", text: " " },
      ])
      .run();
  };
};

export async function mentionCommands(
  query: string,
  workspace: Workspace,
  client: QueryClient,
): Promise<Command[]> {
  const words = query.trim().toLowerCase();
  const people = [...workspace.lookups.users.values()]
    .filter((u) => isMember(u) && u.name.toLowerCase().includes(words))
    .slice(0, PEOPLE)
    .map(
      (u): Command => ({
        id: u.id,
        label: u.name,
        hint: u.is_agent ? t("nav.agent") : undefined,
        icon: <Avatar name={u.name} agent={u.is_agent} size={16} />,
        run: mention(`@${u.name}`, `u:${u.id}`),
      }),
    );
  if (words.length < 2) return people;
  const found = await client.fetchQuery(
    listIssuesOptions({ path: { ws: workspace.id }, query: { q: words, limit: ISSUES } }),
  );
  const issues = found.items.map(
    (issue): Command => ({
      id: issue.id,
      label: issue.title,
      hint: issue.identifier,
      icon: <StatusIcon kind={workspace.lookups.states.get(issue.state_id)?.kind ?? 1} />,
      run: mention(issue.identifier, `i:${issue.id}`),
    }),
  );
  return [...people, ...issues];
}
