/** What a project waits on, and what waits on it. */

import { Link } from "@tanstack/react-router";
import { Link2 } from "lucide-react";
import type { Project } from "@/api/generated";
import { put, remove, useRecords, useWrite } from "@/api/records";
import { ProjectIcon } from "@/features/avatars/icons";
import { Group, Value } from "@/features/issue-detail/property-row";
import { Picker } from "@/features/issues/pickers/picker";
import { useWorkspace } from "@/features/workspace/context";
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
      <Group title="Blocked by">
        <Picker
          multiple
          label="Blocked by"
          placeholder="Waits on..."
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
              aria-label={`Blocked by: ${names.join(", ") || "nothing"}`}
              empty={names.length === 0}
              icon={<Link2 size={15} />}
            >
              {names.join(", ") || "Add dependency"}
            </Value>
          }
        />
      </Group>
      {blocking.length > 0 && (
        <Group title="Blocks">
          <ul aria-label="Blocks">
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
