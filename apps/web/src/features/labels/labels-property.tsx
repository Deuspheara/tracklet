/** The workspace labels of a project or an initiative, in the rail beside it. */
import { Plus } from "lucide-react";
import { IconButton } from "@/components/tracklet/icon-button";
import { Dot, Pill } from "@/components/tracklet/pill";
import { Group } from "@/features/issue-detail/property-row";
import { toggled, workspaceLabelOptions } from "@/features/issues/pickers/options";
import { Picker } from "@/features/issues/pickers/picker";
import { useWorkspace } from "@/features/workspace/context";

export function LabelsProperty({
  value,
  onChange,
}: {
  value: string[];
  onChange: (labelIds: string[]) => void;
}) {
  const { directory, lookups } = useWorkspace();
  return (
    <Group title="Labels">
      <div className="flex flex-wrap items-center gap-1.5">
        {value.flatMap((id) => {
          const label = lookups.labels.get(id);
          return label ? (
            <Pill key={id} lead={<Dot color={label.color} />}>
              {label.name}
            </Pill>
          ) : (
            []
          );
        })}
        <Picker
          multiple
          label="Labels"
          placeholder="Add labels..."
          options={workspaceLabelOptions(directory)}
          selected={value}
          onSelect={(id) => onChange(toggled(value, id))}
          trigger={
            <IconButton label="Add labels">
              <Plus size={14} />
            </IconButton>
          }
        />
      </div>
    </Group>
  );
}
