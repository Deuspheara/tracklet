/** The milestone of the issue's project that it counts towards. */
import { Diamond } from "lucide-react";
import { put, useRecords, useWrite } from "@/api/records";
import { Picker } from "@/features/issues/pickers/picker";
import { Value } from "./property-row";

const NONE = "none";

export function MilestoneProperty({
  issueId,
  projectId,
  value,
}: {
  issueId: string;
  projectId: string;
  value: string | null;
}) {
  const { send } = useWrite();
  const milestones = useRecords("milestone", { field: "project_id", value: projectId });
  const ordered = [...(milestones.data ?? [])].sort((a, b) => (a.sort_key < b.sort_key ? -1 : 1));
  const current = ordered.find((m) => m.id === value);

  return (
    <Picker
      label="Milestone"
      placeholder="Set milestone..."
      options={[
        { id: NONE, label: "No milestone" },
        ...ordered.map((m) => ({ id: m.id, label: m.name, icon: <Diamond size={14} /> })),
      ]}
      selected={[value ?? NONE]}
      onSelect={(id) =>
        send(put("issue_milestone", { issue_id: issueId, milestone_id: id === NONE ? null : id }))
      }
      trigger={
        <Value
          aria-label={`Milestone: ${current?.name ?? "none"}`}
          empty={!current}
          icon={<Diamond size={15} />}
        >
          {current?.name ?? "Set milestone"}
        </Value>
      }
    />
  );
}
