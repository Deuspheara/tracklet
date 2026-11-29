/** An issue's estimate, on its team's scale. */
import { Target } from "lucide-react";
import { Pill } from "@/components/tracklet/pill";
import { useWorkspace } from "@/features/workspace/context";
import { estimateLabel, estimateShort } from "@/lib/estimates";

export function EstimatePill({ teamId, value }: { teamId: string; value: number }) {
  const scale = useWorkspace().lookups.teams.get(teamId)?.estimate_scale ?? 0;
  return (
    <span role="img" aria-label={`Estimate: ${estimateLabel(value, scale)}`}>
      <Pill lead={<Target size={13} />}>{estimateShort(value, scale)}</Pill>
    </span>
  );
}
