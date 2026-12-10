/** The starred pages in the sidebar. */

import { CircleDot, LayoutGrid, RefreshCw, Target } from "lucide-react";
import { TeamMark } from "@/components/tracklet/logo";
import { ProjectIcon } from "@/features/avatars/icons";
import { SidebarLink } from "@/features/shell/sidebar-link";
import { SidebarSection } from "@/features/shell/sidebar-section";
import { useShellData } from "@/features/shell/use-shell-data";
import { useWorkspace } from "@/features/workspace/context";
import { teamColor } from "@/features/workspace/lookups";
import { t } from "@/i18n";
import { useFavorites, useHandOverBrowserFavorites } from "./store";

export function FavoriteLinks() {
  const { slug, lookups, directory } = useWorkspace();
  const starred = useFavorites();
  useHandOverBrowserFavorites();
  const views = useShellData({ enabled: starred.some((f) => f.kind === "view") }).data?.views;
  // What has since been deleted, or made private, is left out.
  const shown = starred.filter(
    (f) => f.kind !== "view" || !views || views.some((v) => v.id === f.id),
  );
  if (shown.length === 0) return null;
  return (
    <SidebarSection id="Favorites" title={t("nav.favorites")}>
      {shown.map(({ kind, id, label }) => {
        switch (kind) {
          case "view":
            return (
              <SidebarLink
                key={id}
                to="/$slug/view/$id"
                params={{ slug, id }}
                icon={<LayoutGrid size={16} />}
                label={views?.find((v) => v.id === id)?.name ?? label}
              />
            );
          case "project":
            return (
              <SidebarLink
                key={id}
                to="/$slug/project/$id/overview"
                params={{ slug, id }}
                icon={<ProjectIcon project={lookups.projects.get(id)} size={16} />}
                label={lookups.projects.get(id)?.name ?? label}
              />
            );
          case "initiative":
            return (
              <SidebarLink
                key={id}
                to="/$slug/initiative/$id"
                params={{ slug, id }}
                icon={<Target size={16} />}
                label={label}
              />
            );
          case "cycle":
            return (
              <SidebarLink
                key={id}
                to="/$slug/cycle/$id"
                params={{ slug, id }}
                icon={<RefreshCw size={16} />}
                label={lookups.cycles.get(id)?.name || label}
              />
            );
          case "team": {
            const team = directory.teams.find((t) => t.id === id);
            if (!team) return null;
            return (
              <SidebarLink
                key={id}
                to="/$slug/team/$key"
                params={{ slug, key: team.key }}
                icon={<TeamMark name={team.name} color={teamColor(team)} size={16} />}
                label={team.name}
              />
            );
          }
          default:
            // An issue is starred under its identifier, followed by its title.
            return (
              <SidebarLink
                key={id}
                to="/$slug/issue/$identifier"
                params={{ slug, identifier: label.split(" ")[0] ?? "" }}
                icon={<CircleDot size={16} />}
                label={label}
              />
            );
        }
      })}
    </SidebarSection>
  );
}
