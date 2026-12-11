/** What a project waits on, and what waits on it. */

import { Link } from "@tanstack/react-router";
import { Link2 } from "lucide-react";
import type { Project } from "@/api/generated";
import { put, remove, useRecords, useWrite } from "@/api/records";
import { ProjectIcon } from "@/features/avatars/icons";
import { Group, Value } from "@/features/issue-detail/property-row";
import { Picker } from "@/features/issues/pickers/picker";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { wouldLoop } from "./dependencies";

export function DependencyProperties({ project }: { project: Project }) {
  const { slug, directory, lookups } = useWorkspace();
  const rows = useRecords("project_dependency");
  const { send } = useWrite();
  const all = rows.data ?? [];
  const waitsOn = all.filter((d) => d.project_id === project.id);
  const blocking = all.filter((d) => d.blocker_id === project.id);
  const names = waitsOn.flatMap((d) => lookups.projects.get(d.blocker_id)?.name ?? []);

  const toggle = (blocker: string) => {
    const row = waitsOn.find((d) => d.blocker_id === blocker);
    send(
      row
        ? remove("project_dependency", row.id)
        : put("project_dependency", { project_id: project.id, blocker_id: blocker }),
    );
  };

  return (
    <>
      <Group title={t("projects.blockedBy")}>
        <Picker
          multiple
          label={t("projects.blockedBy")}
          placeholder={t("projects.waitsOn")}
          options={directory.projects
            .filter(
              (p) =>
                waitsOn.some((d) => d.blocker_id === p.id) || !wouldLoop(all, p.id, project.id),
            )
            .map((p) => ({
              id: p.id,
              label: p.name,
              icon: <ProjectIcon project={p} size={14} />,
            }))}
          selected={waitsOn.map((d) => d.blocker_id)}
          onSelect={toggle}
          trigger={
            <Value
              aria-label={t("projects.blockedByValue", {
                names: names.join(", ") || t("projects.nothing"),
              })}
              empty={names.length === 0}
              icon={<Link2 size={15} />}
            >
              {names.join(", ") || t("projects.addDependency")}
            </Value>
          }
        />
      </Group>
      {blocking.length > 0 && (
        <Group title={t("projects.blocks")}>
          <ul aria-label={t("projects.blocks")}>
            {blocking.map((d) => {
              const other = lookups.projects.get(d.project_id);
              return (
                other && (
                  <li key={d.id}>
                    <Link
                      to="/$slug/project/$id/overview"
                      params={{ slug, id: other.id }}
                      className="flex h-8 items-center gap-2.5 font-medium text-fg"
                    >
                      <ProjectIcon project={other} size={15} />
                      <span className="truncate">{other.name}</span>
                    </Link>
                  </li>
                )
              );
            })}
          </ul>
        </Group>
      )}
    </>
  );
}
