/** Starting a cycle early and moving what is left of one into the next. */

import { useMutation, useQueryClient } from "@tanstack/react-query";
import { toast } from "sonner";
import type { Cycle } from "@/api/generated";
import {
  rollOverCycleMutation,
  startCycleMutation,
} from "@/api/generated/@tanstack/react-query.gen";
import { useWorkspace } from "@/features/workspace/context";
import { staleReads } from "@/features/workspace/invalidation";
import { invalidate } from "@/features/workspace/live";
import { t } from "@/i18n";
import { today } from "@/lib/dates";

export function useCycleActions(cycle: Cycle) {
  const { id: ws } = useWorkspace();
  const client = useQueryClient();
  const changed = ["cycle", "issue"];
  const onSettled = () => invalidate(client, ws, staleReads(changed), changed);
  const path = { ws, cycle: cycle.id };
  const start = useMutation({
    ...startCycleMutation(),
    onSuccess: () => toast.success(t("cycles.startedToast", { name: cycle.name })),
    onSettled,
  });
  const rollOver = useMutation({
    ...rollOverCycleMutation(),
    onSuccess: ({ moved, name }) => toast.success(t("cycles.rolledOver", { count: moved, name })),
    onSettled,
  });
  return {
    start: () => start.mutate({ path, body: { today: today() } }),
    rollOver: () => rollOver.mutate({ path }),
  };
}
