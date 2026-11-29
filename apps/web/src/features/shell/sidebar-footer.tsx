/**
 * The foot of the sidebar: help, and a pill that says your role while everything is well, or
 * that the connection is being made again.
 */
import { CircleHelp } from "lucide-react";
import { IconButton } from "@/components/tracklet/icon-button";
import { useWorkspace } from "@/features/workspace/context";
import { useShell } from "./shell-state";

const role = (level: number) => (level >= 3 ? "Owner" : level === 2 ? "Admin" : "Member");

export function SidebarFooter({ online }: { online: boolean }) {
  const { directory } = useWorkspace();
  const { openHelp } = useShell();
  return (
    <div className="mx-3.5 flex shrink-0 items-center gap-2 pt-1">
      <IconButton label="Shortcuts (?)" onClick={openHelp}>
        <CircleHelp size={15} />
      </IconButton>
      <span
        role="status"
        className="flex h-6 items-center gap-1.5 rounded-full border border-subtle px-2.5 text-xs text-fg-secondary"
      >
        <span
          className={`size-1.5 rounded-full ${online ? "bg-ok" : "bg-fg-quaternary"}`}
          aria-hidden
        />
        {online ? role(directory.me.role) : "Reconnecting"}
        {online && <span className="sr-only">Online</span>}
      </span>
    </div>
  );
}
