/** The rail beside a project's overview. */

import { Archive, Users } from "lucide-react";
import type { Project } from "@/api/generated";
import { archive, useWrite } from "@/api/records";
import { Avatar, NoAvatar } from "@/components/tracklet/avatar";
import { DateInput } from "@/components/tracklet/date-input";
import { ConfirmButton } from "@/components/tracklet/form";
import { PriorityIcon } from "@/components/tracklet/priority-icon";
import { StatusIcon } from "@/components/tracklet/status-icon";
import { Button } from "@/components/ui/button";
import { ProjectIconPicker } from "@/features/avatars/picker";
import { Group, Value } from "@/features/issue-detail/property-row";
import { Picker } from "@/features/issues/pickers/picker";
import { AssigneePicker, PriorityPicker } from "@/features/issues/pickers/property-pickers";
import { LabelsProperty } from "@/features/labels/labels-property";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { PRIORITIES } from "@/lib/priority";
import { isMember } from "@/lib/roles";
import { DependencyProperties } from "./dependency-properties";
import { PROJECT_STATUS, PROJECT_STATUSES } from "./status";
import { useProjectChanges } from "./use-project";

export function ProjectProperties({
  project,
  onArchived,
}: {
  project: Project;
  onArchived: () => void;
}) {
  const { directory, lookups } = useWorkspace();
  const changes = useProjectChanges(project.id);
  const { write } = useWrite();
  const status = PROJECT_STATUS[project.status];
  const lead = project.lead_id ? lookups.users.get(project.lead_id) : undefined;
  const teams = project.team_ids.flatMap((id) => lookups.teams.get(id) ?? []);
  const members = changes.members.flatMap((id) => lookups.users.get(id) ?? []);
  const names = (list: { name: string }[]) => list.map((x) => x.name).join(", ");

  return (
    <div className="flex flex-col px-5 pt-4 pb-8">
      <div className="flex flex-col gap-1">
        <Picker
          label={t("projects.status")}
          placeholder={t("projects.changeStatus")}
          options={PROJECT_STATUSES.map((id) => ({
            id,
            label: PROJECT_STATUS[id].label,
            icon: <StatusIcon kind={PROJECT_STATUS[id].kind} />,
          }))}
          selected={[project.status]}
          onSelect={(id) =>
            changes.change({ state: PROJECT_STATUS[id as Project["status"]].stored })
          }
          trigger={
            <Value
              aria-label={t("field.statusValue", { value: status.label })}
              icon={<StatusIcon kind={status.kind} />}
            >
              {status.label}
            </Value>
          }
        />
        <PriorityPicker
          value={project.priority}
          onChange={changes.prioritize}
          trigger={
            <Value
              aria-label={t("field.priorityValue", { value: PRIORITIES[project.priority] ?? "" })}
              empty={project.priority === 0}
              icon={<PriorityIcon priority={project.priority} />}
            >
              {project.priority === 0 ? t("field.setPriority") : PRIORITIES[project.priority]}
            </Value>
          }
        />
        <AssigneePicker
          value={project.lead_id ?? null}
          onChange={(lead_id) => changes.change({ lead_id })}
          trigger={
            <Value
              aria-label={t("projects.leadValue", { name: lead?.name ?? t("common.none") })}
              empty={!lead}
              icon={lead ? <Avatar name={lead.name} size={18} /> : <NoAvatar size={16} />}
            >
              {lead?.name ?? t("projects.setLead")}
            </Value>
          }
        />
      </div>
      <LabelsProperty value={project.label_ids} onChange={changes.label} />
      <Group title={t("projects.teams")}>
        <Picker
          multiple
          label={t("projects.teams")}
          placeholder={t("projects.addTeams")}
          options={directory.teams.map((team) => ({ id: team.id, label: team.name }))}
          selected={project.team_ids}
          onSelect={changes.toggleTeam}
          trigger={
            <Value
              aria-label={t("projects.teamsValue", { names: names(teams) || t("common.none") })}
              empty={teams.length === 0}
              icon={<Users size={15} />}
            >
              {names(teams) || t("projects.addTeamsEmpty")}
            </Value>
          }
        />
      </Group>
      <Group title={t("projects.members")}>
        <Picker
          multiple
          label={t("projects.members")}
          placeholder={t("projects.addMembers")}
          options={directory.users
            // A removed person still on the project stays listed, so they can be taken off.
            .filter((u) => isMember(u) || changes.members.includes(u.id))
            .map((u) => ({
              id: u.id,
              label: u.name,
              icon: <Avatar name={u.name} agent={u.is_agent} size={16} />,
            }))}
          selected={changes.members}
          onSelect={changes.toggleMember}
          trigger={
            <Value
              aria-label={t("projects.membersValue", { names: names(members) || t("common.none") })}
              empty={members.length === 0}
              icon={<Users size={15} />}
            >
              {names(members) || t("projects.addMembersEmpty")}
            </Value>
          }
        />
      </Group>
      {(["start_date", "target_date"] as const).map((field) => {
        const title = field === "start_date" ? t("projects.startDate") : t("projects.targetDate");
        const day = field === "start_date" ? project.start_on : project.target_on;
        return (
          <Group key={field} title={title}>
            <DateInput
              aria-label={title}
              value={day ?? null}
              onSave={(next) => changes.change({ [field]: next })}
            />
          </Group>
        );
      })}
      <DependencyProperties project={project} />
      <Group title={t("projects.icon")}>
        <ProjectIconPicker project={project} onColor={(color) => changes.change({ color })} />
      </Group>
      <div className="mt-6">
        <ConfirmButton
          title={t("projects.archiveTitle")}
          description={t("projects.archiveNote")}
          confirm={t("projects.archive")}
          onConfirm={() => void write(archive("project", project.id)).then(onArchived)}
          trigger={(open) => (
            <Button variant="outline" size="sm" onClick={open}>
              <Archive /> {t("projects.archiveProject")}
            </Button>
          )}
        />
      </div>
    </div>
  );
}
