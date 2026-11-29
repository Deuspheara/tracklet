/** One project as the list reads it, and the writes that change it. */
import { useQuery } from "@tanstack/react-query";
import { listProjectsOptions } from "@/api/generated/@tanstack/react-query.gen";
import { type Fields, insert, put, remove, update, useRecords, useWrite } from "@/api/records";
import { useWorkspace } from "@/features/workspace/context";

export function useProject(projectId: string) {
  const { id: ws } = useWorkspace();
  const query = useQuery({
    ...listProjectsOptions({ path: { ws } }),
    select: (projects) => projects.find((p) => p.id === projectId),
  });
  return { project: query.data, isPending: query.isPending, error: query.error };
}

export function useProjectChanges(projectId: string) {
  const { send } = useWrite();
  const filter = { field: "project_id", value: projectId } as const;
  const teams = useRecords("project_team", filter);
  const members = useRecords("project_member", filter);

  return {
    members: members.data?.map((m) => m.user_id) ?? [],
    change: (fields: Fields<"project">) => send(update("project", projectId, fields)),
    prioritize: (priority: number) =>
      send(put("project_plan", { project_id: projectId, priority })),
    label: (label_ids: string[]) => send(put("project_plan", { project_id: projectId, label_ids })),
    toggleTeam: (teamId: string) => {
      const row = teams.data?.find((t) => t.team_id === teamId);
      send(
        row
          ? remove("project_team", row.id)
          : insert("project_team", { project_id: projectId, team_id: teamId }),
      );
    },
    toggleMember: (userId: string) => {
      const row = members.data?.find((m) => m.user_id === userId);
      send(
        row
          ? remove("project_member", row.id)
          : insert("project_member", { project_id: projectId, user_id: userId }),
      );
    },
  };
}
