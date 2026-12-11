/** The others who have this issue open. */

import { useSyncExternalStore } from "react";
import { Avatar } from "@/components/tracklet/avatar";
import { useWorkspace } from "@/features/workspace/context";
import { userName } from "@/features/workspace/lookups";
import { t } from "@/i18n";
import { subscribe, viewersOf } from "./store";

export function Viewers({ issueId }: { issueId: string }) {
  const { id: ws, lookups } = useWorkspace();
  const viewers = useSyncExternalStore(subscribe, () => viewersOf(ws, issueId));
  if (viewers.length === 0) return null;
  return (
    <ul aria-label={t("chrome.alsoHere")} className="mr-1 flex items-center gap-1.5">
      {viewers.map((viewer) => {
        const name = userName(lookups, viewer.userId);
        const said = viewer.typing ? t("chrome.typing", { name }) : name;
        return (
          <li
            key={viewer.userId}
            title={said}
            className="flex items-center gap-1.5 rounded-full border border-subtle py-0.5 pr-2 pl-0.5 text-xs text-fg-secondary"
          >
            <Avatar name={name} agent={lookups.users.get(viewer.userId)?.is_agent} />
            <span className="max-sm:sr-only">{said}</span>
          </li>
        );
      })}
    </ul>
  );
}
