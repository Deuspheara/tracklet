/** The "More" row: the workspace pages without a row of their own. */

import { Link } from "@tanstack/react-router";
import {
  Activity,
  CircleHelp,
  LayoutDashboard,
  MoreHorizontal,
  RefreshCw,
  Search,
  Settings,
  Tag,
  UserRound,
  Users,
} from "lucide-react";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { useShell } from "./shell-state";

export function MoreMenu() {
  const { slug } = useWorkspace();
  const { openHelp } = useShell();
  const params = { slug };
  const pages = [
    { label: t("nav.allCycles"), icon: RefreshCw, to: "/$slug/cycles" },
    { label: t("nav.pulse"), icon: Activity, to: "/$slug/pulse" },
    { label: t("nav.dashboards"), icon: LayoutDashboard, to: "/$slug/dashboards" },
    { label: t("nav.search"), icon: Search, to: "/$slug/search" },
    { label: t("nav.members"), icon: UserRound, to: "/$slug/settings/members" },
    { label: t("nav.labels"), icon: Tag, to: "/$slug/settings/labels" },
    { label: t("nav.teams"), icon: Users, to: "/$slug/settings/teams" },
    { label: t("nav.settings"), icon: Settings, to: "/$slug/settings/preferences" },
  ] as const;
  return (
    <DropdownMenu>
      <DropdownMenuTrigger className="transition-none mx-3.5 mb-px flex h-(--size-sidebar-item-h) shrink-0 items-center gap-2 rounded-(--radius-item) pr-1.5 pl-1.5 text-fg-secondary hover:bg-row-hover data-popup-open:bg-sidebar-active">
        <span className="flex size-4 items-center justify-center text-fg-meta">
          <MoreHorizontal size={16} />
        </span>
        {t("nav.more")}
      </DropdownMenuTrigger>
      <DropdownMenuContent align="start" className="w-56">
        {pages.map((page) => (
          <DropdownMenuItem key={page.label} render={<Link to={page.to} params={params} />}>
            <page.icon size={14} />
            {page.label}
          </DropdownMenuItem>
        ))}
        <DropdownMenuItem onClick={openHelp}>
          <CircleHelp size={14} />
          {t("nav.shortcuts")}
        </DropdownMenuItem>
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
