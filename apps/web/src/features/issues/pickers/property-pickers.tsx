/**
 * One picker per issue property. Each takes the current value and reports the new one, so lists,
 * the issue page and the new-issue form share them. `null` means "cleared".
 */
import type { ReactElement } from "react";
import { useWorkspace } from "@/features/workspace/context";
import {
  assigneeOptions,
  cycleOptions,
  delegateOptions,
  labelOptions,
  NONE,
  priorityOptions,
  projectOptions,
  statusOptions,
  toggled,
} from "./options";
import { Picker } from "./picker";

interface Common {
  trigger: ReactElement;
  open?: boolean;
  onOpenChange?: (open: boolean) => void;
}

const orNull = (id: string) => (id === NONE ? null : id);

export function StatusPicker({
  teamId,
  value,
  onChange,
  ...rest
}: Common & {
  teamId: string;
  value: string | null;
  onChange: (stateId: string) => void;
}) {
  const team = useWorkspace().lookups.teams.get(teamId);
  return (
    <Picker
      label="Status"
      placeholder="Change status..."
      options={team ? statusOptions(team) : []}
      selected={value ? [value] : []}
      onSelect={onChange}
      {...rest}
    />
  );
}

export function PriorityPicker({
  value,
  onChange,
  ...rest
}: Common & {
  value: number;
  onChange: (priority: number) => void;
}) {
  return (
    <Picker
      label="Priority"
      placeholder="Set priority..."
      options={priorityOptions}
      selected={[String(value)]}
      onSelect={(id) => onChange(Number(id))}
      {...rest}
    />
  );
}

export function AssigneePicker({
  value,
  onChange,
  ...rest
}: Common & {
  value: string | null;
  onChange: (userId: string | null) => void;
}) {
  const { directory } = useWorkspace();
  return (
    <Picker
      label="Assignee"
      placeholder="Assign to..."
      options={assigneeOptions(directory)}
      selected={[value ?? NONE]}
      onSelect={(id) => onChange(orNull(id))}
      {...rest}
    />
  );
}

export function DelegatePicker({
  value,
  onChange,
  ...rest
}: Common & {
  value: string | null;
  onChange: (agentId: string | null) => void;
}) {
  const { directory } = useWorkspace();
  return (
    <Picker
      label="Delegate"
      placeholder="Delegate to agent..."
      options={delegateOptions(directory)}
      selected={[value ?? NONE]}
      onSelect={(id) => onChange(orNull(id))}
      {...rest}
    />
  );
}

export function LabelPicker({
  teamId,
  value,
  onChange,
  ...rest
}: Common & {
  teamId: string;
  value: string[];
  onChange: (labelIds: string[]) => void;
}) {
  const { directory } = useWorkspace();
  return (
    <Picker
      multiple
      label="Labels"
      placeholder="Add labels..."
      options={labelOptions(directory, teamId)}
      selected={value}
      onSelect={(id) => onChange(toggled(value, id))}
      {...rest}
    />
  );
}

export function ProjectPicker({
  value,
  onChange,
  ...rest
}: Common & {
  value: string | null;
  onChange: (projectId: string | null) => void;
}) {
  const { directory } = useWorkspace();
  return (
    <Picker
      label="Project"
      placeholder="Set project..."
      options={projectOptions(directory)}
      selected={[value ?? NONE]}
      onSelect={(id) => onChange(orNull(id))}
      {...rest}
    />
  );
}

export function CyclePicker({
  teamId,
  value,
  onChange,
  ...rest
}: Common & {
  teamId: string;
  value: string | null;
  onChange: (cycleId: string | null) => void;
}) {
  const { directory } = useWorkspace();
  return (
    <Picker
      label="Cycle"
      placeholder="Set cycle..."
      options={cycleOptions(directory, teamId)}
      selected={[value ?? NONE]}
      onSelect={(id) => onChange(orNull(id))}
      {...rest}
    />
  );
}
