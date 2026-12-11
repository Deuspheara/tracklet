/** The pages of one kind, in the order they are listed, and the way to each. */

import { useNavigate } from "@tanstack/react-router";
import { Building2, Layers, RefreshCw, Target } from "lucide-react";
import { useRecords } from "@/api/records";
import { ProjectIcon } from "@/features/avatars/icons";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import type { SwitchKind } from "./switcher-store";

export function usePages(kind: SwitchKind) {
  const { slug, directory, lookups, session } = useWorkspace();
  const navigate = useNavigate();
  const views = useRecords("view", undefined, { enabled: kind === "view" });
  const initiatives = useRecords("initiative", undefined, { enabled: kind === "initiative" });
  const byName = <T extends { label: string }>(list: T[]) =>
    list.sort((a, b) => a.label.localeCompare(b.label));

  const options = {
    project: () =>
      directory.projects.map((p) => ({
        id: p.id,
        label: p.name,
        icon: <ProjectIcon project={p} size={14} />,
      })),
    cycle: () =>
      directory.cycles.map((c) => ({
        id: c.id,
        label: `${lookups.teams.get(c.team_id)?.key} · ${c.name || t("issue.cycleNumber", { number: c.number })}`,
        icon: <RefreshCw size={14} />,
      })),
    view: () =>
      byName(
        (views.data ?? []).map((v) => ({ id: v.id, label: v.name, icon: <Layers size={14} /> })),
      ),
    initiative: () =>
      byName(
        (initiatives.data ?? [])
          .filter((i) => i.archived_at === null)
          .map((i) => ({ id: i.id, label: i.name, icon: <Target size={14} /> })),
      ),
    workspace: () =>
      session.workspaces.map((w) => ({
        id: w.slug,
        label: w.name,
        icon: <Building2 size={14} />,
      })),
  }[kind]();

  const go = (id: string) => {
    if (kind === "workspace") void navigate({ to: "/$slug", params: { slug: id } });
    else if (kind === "project") {
      void navigate({ to: "/$slug/project/$id/overview", params: { slug, id } });
    } else {
      void navigate({ to: `/$slug/${kind}/$id`, params: { slug, id } });
    }
  };

  return { options, go };
}
