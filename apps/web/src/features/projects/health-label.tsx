import type { Health } from "@/api/generated";
import { Dot } from "@/components/tracklet/pill";
import { HEALTH } from "./status";

export function HealthLabel({ health }: { health: Health }) {
  const { label, color } = HEALTH[health];
  return (
    // The dot carries the colour: as lettering it is too faint on a light page.
    <span
      className="inline-flex h-6 items-center gap-1.5 rounded-full px-2.5 text-xs font-medium text-fg-secondary"
      style={{ background: `color-mix(in oklab, ${color} 14%, transparent)` }}
    >
      <Dot color={color} size={6} />
      {label}
    </span>
  );
}
