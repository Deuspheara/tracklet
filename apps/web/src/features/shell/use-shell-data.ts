/**
 * What the frame of the app shows beside every screen: how much waits unread and in the triage
 * queues, how many drafts there are and which saved views. One request, shared by those who ask.
 */
import { useQuery } from "@tanstack/react-query";
import { getShellOptions } from "@/api/generated/@tanstack/react-query.gen";
import { useWorkspace } from "@/features/workspace/context";

export function useShellData({ enabled = true }: { enabled?: boolean } = {}) {
  const { id: ws } = useWorkspace();
  return useQuery({ ...getShellOptions({ path: { ws } }), enabled });
}
