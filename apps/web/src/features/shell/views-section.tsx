/** The saved views you can see: the workspace's first, then teams', then your own. */

import { Layers } from "lucide-react";
import { scopeOf } from "@/features/views/model";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { SidebarLink } from "./sidebar-link";
import { SidebarSection } from "./sidebar-section";
import { useShellData } from "./use-shell-data";

const ORDER = { workspace: 0, team: 1, personal: 2 };

export function ViewsSection() {
  const { slug } = useWorkspace();
  const views = useShellData().data?.views;
  const listed = [...(views ?? [])].sort(
    (a, b) => ORDER[scopeOf(a)] - ORDER[scopeOf(b)] || a.name.localeCompare(b.name),
  );
  if (listed.length === 0) return null;
  return (
    <SidebarSection id="Views" title={t("nav.views")}>
      {listed.map((view) => (
        <SidebarLink
          key={view.id}
          to="/$slug/view/$id"
          params={{ slug, id: view.id }}
          icon={<Layers size={16} />}
          label={view.name}
        />
      ))}
    </SidebarSection>
  );
}
