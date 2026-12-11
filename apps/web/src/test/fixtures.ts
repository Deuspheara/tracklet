/** A small workspace for tests. */
import type { Directory, IssueSummary } from "@/api/generated";

const id = (n: number) => `00000000-0000-7000-8000-${String(n).padStart(12, "0")}`;

export const ids = {
  ws: id(1),
  team: id(2),
  todo: id(3),
  progress: id(4),
  me: id(5),
  project: id(6),
  issue: id(7),
};

export const directory: Directory = {
  workspace_id: ids.ws,
  name: "Acme",
  me: { user_id: ids.me, role: 3 },
  teams: [
    {
      id: ids.team,
      key: "ENG",
      name: "Engineering",
      member_ids: [ids.me],
      estimate_scale: 0,
      states: [
        { id: ids.todo, name: "Todo", kind: 1, color: "#ccc" },
        { id: ids.progress, name: "In Progress", kind: 2, color: "#fc0" },
      ],
    },
  ],
  users: [
    {
      id: ids.me,
      name: "Ada",
      email: "ada@acme.test",
      color: "#555",
      is_agent: false,
      blocked: false,
      role: 3,
      avatar: { character: "cat", face: "smile", color: "#555" },
    },
  ],
  labels: [],
  projects: [{ id: ids.project, name: "Atlas", color: "#55f", icon: "rocket-launch" }],
  cycles: [],
};

export const issue = (changes: Partial<IssueSummary> = {}): IssueSummary => ({
  id: ids.issue,
  identifier: "ENG-1",
  number: 1,
  team_id: ids.team,
  title: "First",
  state_id: ids.todo,
  priority: 0,
  creator_id: ids.me,
  label_ids: [],
  created_at: 0,
  updated_at: 0,
  state_since: 0,
  sub_issues: { total: 0, done: 0 },
  ...changes,
});
