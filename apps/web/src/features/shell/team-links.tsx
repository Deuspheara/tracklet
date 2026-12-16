/** One team's folder in the sidebar and the pages in it. */

import { useRouterState } from "@tanstack/react-router";
import { Box, ChevronDown, Copy, FileText, Inbox, Layers, RefreshCw } from "lucide-react";
import type { DirectoryTeam } from "@/api/generated";
import { TeamMark } from "@/components/tracklet/logo";
import { useWorkspace } from "@/features/workspace/context";
import { teamColor } from "@/features/workspace/lookups";
import { t } from "@/i18n";
import { useOpen } from "./folded";
import { SidebarLink } from "./sidebar-link";

/** `waiting` is how much its triage queue holds; absent for a team with triage off. */
export function TeamLinks({
  team,
  waiting,
  only = false,
}: {
  team: DirectoryTeam;
  waiting?: number;
  /** There is no other team: its pages show without asking. */
  only?: boolean;
}) {
  const { slug } = useWorkspace();
  // Closed until asked for, except the team that is showing and one whose triage queue waits.
  const at = useRouterState({ select: (state) => state.location });
  const here =
    at.pathname.includes(`/team/${team.key}`) ||
    // An issue of the team: its folder stays, so the sidebar does not jump on opening one.
    at.pathname.includes(`/issue/${team.key}-`) ||
    (at.search as { team?: unknown }).team === team.key;
  const [open, toggle] = useOpen(`team:${team.id}`, here || only || !!waiting);
  const params = { slug, key: team.key };
  const filtered = { params: { slug }, search: { team: team.key } };
  return (
    <div className="flex flex-col">
      <button
        type="button"
        aria-expanded={open}
        onClick={toggle}
        className="transition-none mx-3.5 mb-px flex h-(--size-sidebar-item-h) items-center gap-2 rounded-(--radius-item) pl-1.5 text-fg-secondary hover:bg-row-hover"
      >
        <TeamMark name={team.name} color={teamColor(team)} size={16} />
        <span className="truncate">{team.name}</span>
        <ChevronDown size={12} className={`text-fg-meta ${open ? "" : "-rotate-90"}`} aria-hidden />
      </button>
      {open && (
        <>
          {waiting !== undefined && <TriageLink team={team} waiting={waiting} />}
          <SidebarLink
            to="/$slug/team/$key"
            params={params}
            icon={<Copy size={16} />}
            label={t("nav.issues")}
            indent
          />
          <SidebarLink
            to="/$slug/team/$key/cycles"
            params={params}
            icon={<RefreshCw size={16} />}
            label={t("nav.cycles")}
            indent
          />
          <SidebarLink
            {...filtered}
            to="/$slug/projects"
            icon={<Box size={16} />}
            label={t("nav.projects")}
            activeOptions={{ includeSearch: true }}
            indent
          />
          <SidebarLink
            {...filtered}
            to="/$slug/views"
            icon={<Layers size={16} />}
            label={t("nav.views")}
            activeOptions={{ includeSearch: true }}
            indent
          />
          <SidebarLink
            {...filtered}
            to="/$slug/documents"
            icon={<FileText size={16} />}
            label={t("nav.documents")}
            activeOptions={{ includeSearch: true }}
            indent
          />
        </>
      )}
    </div>
  );
}

/** Only teams with triage on have a queue, which says how much waits in it. */
function TriageLink({ team, waiting }: { team: DirectoryTeam; waiting: number }) {
  const { slug } = useWorkspace();
  return (
    <SidebarLink
      to="/$slug/team/$key/triage"
      params={{ slug, key: team.key }}
      icon={<Inbox size={16} />}
      label={t("nav.triage")}
      badge={waiting}
      indent
    />
  );
}
