import { queryOptions, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import type { Inbox } from "@/api/generated";
import {
  archiveNotificationMutation,
  getInboxOptions,
  markInboxReadMutation,
  markNotificationMutation,
  snoozeNotificationMutation,
} from "@/api/generated/@tanstack/react-query.gen";
import { useWorkspace } from "@/features/workspace/context";
import { invalidate } from "@/features/workspace/live";

/** The inbox, with what is snoozed or without. */
export const inboxOptions = (ws: string, snoozed = false) =>
  queryOptions(getInboxOptions({ path: { ws }, query: { snoozed } }));

export function useInbox(snoozed = false) {
  const { id: ws } = useWorkspace();
  const client = useQueryClient();
  const query = useQuery(inboxOptions(ws, snoozed));
  // Each write answers with the inbox as it now is, the snoozed aside.
  const onSuccess = (inbox: Inbox) => {
    client.setQueryData(inboxOptions(ws).queryKey, inbox);
    // The count beside the inbox, and with snoozed ones shown the list without them.
    void invalidate(client, ws, new Set(snoozed ? ["getShell", "getInbox"] : ["getShell"]));
  };
  const mark = useMutation({ ...markNotificationMutation(), onSuccess });
  const markAll = useMutation({ ...markInboxReadMutation(), onSuccess });
  const archive = useMutation({ ...archiveNotificationMutation(), onSuccess });
  const snooze = useMutation({ ...snoozeNotificationMutation(), onSuccess });
  return {
    query,
    markRead: (notification: string, read = true) =>
      mark.mutate({ path: { ws, notification }, body: { read } }),
    markAllRead: () => markAll.mutate({ path: { ws } }),
    archive: (notification: string) => archive.mutate({ path: { ws, notification } }),
    /** Hide until then; `null` brings it back. */
    snooze: (notification: string, until: number | null) =>
      snooze.mutate({ path: { ws, notification }, body: { until } }),
  };
}
