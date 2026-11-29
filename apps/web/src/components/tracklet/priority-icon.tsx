/** Priority glyph: 0 none (dashes), 1 urgent (orange square), 2 high, 3 medium, 4 low (bars). */

import { PRIORITIES } from "@/lib/priority";
import high from "../../../../../assets/icons/tracklet/priority-high.svg?raw";
import low from "../../../../../assets/icons/tracklet/priority-low.svg?raw";
import medium from "../../../../../assets/icons/tracklet/priority-medium.svg?raw";
import none from "../../../../../assets/icons/tracklet/priority-none.svg?raw";
import urgent from "../../../../../assets/icons/tracklet/priority-urgent.svg?raw";
import { Glyph } from "./glyph";

const SHAPES = [none, urgent, high, medium, low];
const COLORS = ["quaternary", "", "secondary", "secondary", "secondary"];

export function PriorityIcon({ priority, size = 14 }: { priority: number; size?: number }) {
  const color =
    priority === 1 ? "var(--t-urgent)" : `var(--t-text-${COLORS[priority] || "quaternary"})`;
  return (
    <Glyph
      svg={SHAPES[priority] ?? none}
      size={size}
      color={color}
      label={PRIORITIES[priority] ?? PRIORITIES[0]}
    />
  );
}
