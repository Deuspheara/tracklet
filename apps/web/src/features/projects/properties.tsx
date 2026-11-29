/** The rail beside a project's overview. */
import { Archive, Users } from "lucide-react";
import type { Project } from "@/api/generated";
import { archive, useWrite } from "@/api/records";
import { Avatar, NoAvatar } from "@/components/tracklet/avatar";
import { ColorPicker } from "@/components/tracklet/color-picker";
import { ConfirmButton, TextInput } from "@/components/tracklet/form";
import { PriorityIcon } from "@/components/tracklet/priority-icon";
import { StatusIcon } from "@/components/tracklet/status-icon";
import { Button } from "@/components/ui/button";
import { Group, Value } from "@/features/issue-detail/property-row";
import { Picker } from "@/features/issues/pickers/picker";
import { AssigneePicker, PriorityPicker } from "@/features/issues/pickers/property-pickers";
import { LabelsProperty } from "@/features/labels/labels-property";
import { useWorkspace } from "@/features/workspace/context";
import { dayToInput, inputToDay } from "@/lib/dates";
import { PRIORITIES } from "@/lib/priority";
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
          label="Project status"
          placeholder="Change status..."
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
            <Value aria-label={`Status: ${status.label}`} icon={<StatusIcon kind={status.kind} />}>
              {status.label}
            </Value>
          }
        />
        <PriorityPicker
          value={project.priority}
          onChange={changes.prioritize}
          trigger={
            <Value
              aria-label={`Priority: ${PRIORITIES[project.priority]}`}
              empty={project.priority === 0}
              icon={<PriorityIcon priority={project.priority} />}
            >
              {project.priority === 0 ? "Set priority" : PRIORITIES[project.priority]}
            </Value>
          }
        />
        <AssigneePicker
          value={project.lead_id ?? null}
          onChange={(lead_id) => changes.change({ lead_id })}
          trigger={
            <Value
              aria-label={`Lead: ${lead?.name ?? "none"}`}
              empty={!lead}
              icon={lead ? <Avatar name={lead.name} size={18} /> : <NoAvatar size={16} />}
            >
              {lead?.name ?? "Set lead"}
            </Value>
          }
        />
      </div>
      <LabelsProperty value={project.label_ids} onChange={changes.label} />
      <Group title="Teams">
        <Picker
          multiple
          label="Teams"
          placeholder="Add teams..."
          options={directory.teams.map((t) => ({ id: t.id, label: t.name }))}
          selected={project.team_ids}
          onSelect={changes.toggleTeam}
          trigger={
            <Value
              aria-label={`Teams: ${names(teams) || "none"}`}
              empty={teams.length === 0}
              icon={<Users size={15} />}
            >
              {names(teams) || "Add teams"}
            </Value>
          }
        />
      </Group>
      <Group title="Members">
        <Picker
          multiple
          label="Members"
          placeholder="Add members..."
          options={directory.users.map((u) => ({
            id: u.id,
            label: u.name,
            icon: <Avatar name={u.name} agent={u.is_agent} size={16} />,
          }))}
          selected={changes.members}
          onSelect={changes.toggleMember}
          trigger={
            <Value
              aria-label={`Members: ${names(members) || "none"}`}
              empty={members.length === 0}
              icon={<Users size={15} />}
            >
              {names(members) || "Add members"}
            </Value>
          }
        />
      </Group>
      {(["start_date", "target_date"] as const).map((field) => {
        const title = field === "start_date" ? "Start date" : "Target date";
        const day = field === "start_date" ? project.start_on : project.target_on;
        return (
          <Group key={field} title={title}>
            <TextInput
              type="date"
              aria-label={title}
              value={day != null ? dayToInput(day) : ""}
              onChange={(e) => changes.change({ [field]: inputToDay(e.target.value) })}
            />
          </Group>
        );
      })}
      <DependencyProperties project={project} />
      <Group title="Colour">
        <ColorPicker
          label="Project colour"
          value={project.color}
          onChange={(color) => changes.change({ color })}
        />
      </Group>
      <div className="mt-6">
        <ConfirmButton
          title="Archive this project?"
          description="Its issues stay. The desktop app's archive can restore it."
          confirm="Archive"
          onConfirm={() => void write(archive("project", project.id)).then(onArchived)}
          trigger={(open) => (
            <Button variant="outline" size="sm" onClick={open}>
              <Archive /> Archive project
            </Button>
          )}
        />
      </div>
    </div>
  );
}
