import { useQuery } from "@tanstack/react-query";
import { listCyclesOptions } from "@/api/generated/@tanstack/react-query.gen";
import { useWorkspace } from "@/features/workspace/context";

export function useCycles(teamId: string) {
  const { id: ws } = useWorkspace();
  return useQuery(listCyclesOptions({ path: { ws }, query: { team: teamId } }));
}
