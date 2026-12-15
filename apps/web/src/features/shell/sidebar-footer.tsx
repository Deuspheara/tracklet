/**
 * The foot of the sidebar: help, and a pill that says your role while everything is well, or
 * that the connection is being made again.
 */

import { CircleHelp } from "lucide-react";
import { IconButton } from "@/components/tracklet/icon-button";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { useShell } from "./shell-state";

const role = (level: number) =>
  t(level >= 3 ? "role.owner" : level === 2 ? "role.admin" : "role.member");

export function SidebarFooter({ online, help = true }: { online: boolean; help?: boolean }) {
  const { directory } = useWorkspace();
  const { openHelp } = useShell();
  return (
    <div className="mx-3.5 flex shrink-0 items-center gap-2 pt-1">
      {help && (
        <IconButton label={t("nav.shortcutsKey")} onClick={openHelp}>
          <CircleHelp size={15} />
        </IconButton>
      )}
      <span
        role="status"
        className="flex h-6 items-center gap-1.5 rounded-full border border-subtle px-2.5 text-xs text-fg-secondary"
      >
        <span
          className={`size-1.5 rounded-full ${online ? "bg-ok" : "bg-fg-quaternary"}`}
          aria-hidden
        />
        {online ? role(directory.me.role) : t("status.reconnecting")}
        {online && <span className="sr-only">{t("status.online")}</span>}
      </span>
    </div>
  );
}
