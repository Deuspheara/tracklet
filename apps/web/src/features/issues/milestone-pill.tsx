import { Diamond } from "lucide-react";
import { useRecords } from "@/api/records";
import { Pill } from "@/components/tracklet/pill";

export function MilestonePill({ id }: { id: string }) {
  // One reading serves every row.
  const name = useRecords("milestone").data?.find((m) => m.id === id)?.name;
  return name ? (
    <Pill lead={<Diamond size={14} />} className="max-w-40">
      {name}
    </Pill>
  ) : null;
}
