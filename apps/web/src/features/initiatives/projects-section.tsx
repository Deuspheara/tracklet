/** The projects that serve an initiative. */

import { Link } from "@tanstack/react-router";
import { Plus, X } from "lucide-react";
import type { Project } from "@/api/generated";
import { insert, remove, useRecords, useWrite } from "@/api/records";
import { IconButton } from "@/components/tracklet/icon-button";
import { ProgressBar } from "@/components/tracklet/progress";
import { ProjectIcon } from "@/features/avatars/icons";
import { Section } from "@/features/issue-detail/section";
import { Picker } from "@/features/issues/pickers/picker";
import { HealthLabel } from "@/features/projects/health-label";
import { percent } from "@/features/projects/status";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";

export function ProjectsSection({
  initiativeId,
  projects,
}: {
  initiativeId: string;
  projects: Project[];
}) {
  const { slug } = useWorkspace();
  const { send } = useWrite();
  const rows = useRecords("initiative_project", { field: "initiative_id", value: initiativeId });
  const linked = new Map(rows.data?.map((r) => [r.project_id, r.id]));
  const toggle = (projectId: string) => {
    const row = linked.get(projectId);
    send(
      row
        ? remove("initiative_project", row)
        : insert("initiative_project", { initiative_id: initiativeId, project_id: projectId }),
    );
  };

  return (
    <Section
      title={t("projects.title")}
      action={
        <Picker
          multiple
          label={t("projects.title")}
          placeholder={t("initiatives.addProjectsHint")}
          options={projects.map((p) => ({
            id: p.id,
            label: p.name,
            icon: <ProjectIcon project={p} size={14} />,
          }))}
          selected={[...linked.keys()]}
          onSelect={toggle}
          trigger={
            <IconButton label={t("initiatives.addProjects")}>
              <Plus size={14} />
            </IconButton>
          }
        />
      }
    >
      <ul>
        {projects
          .filter((p) => linked.has(p.id))
          .map((p) => (
            <li
              key={p.id}
              className="group flex items-center rounded-(--radius-item) hover:bg-row-hover"
            >
              <Link
                to="/$slug/project/$id/overview"
                params={{ slug, id: p.id }}
                className="flex h-(--size-sub-row-h) min-w-0 flex-1 items-center gap-2.5 px-2"
              >
                <ProjectIcon project={p} size={15} />
                <span className="truncate font-medium text-fg">{p.name}</span>
                <span className="ml-auto text-xs">
                  {p.health && <HealthLabel health={p.health} />}
                </span>
                <ProgressBar percent={percent(p.progress.done, p.progress.total)} />
              </Link>
              <IconButton
                label={t("common.removeName", { name: p.name })}
                onClick={() => toggle(p.id)}
              >
                <X size={14} />
              </IconButton>
            </li>
          ))}
      </ul>
    </Section>
  );
}
