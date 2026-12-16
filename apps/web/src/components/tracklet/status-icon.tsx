/** Workflow status glyph: the desktop's own SVGs. kind: 0 backlog … 4 canceled. */
import backlog from "../../../../../assets/icons/tracklet/status-backlog.svg?raw";
import canceled from "../../../../../assets/icons/tracklet/status-canceled.svg?raw";
import done from "../../../../../assets/icons/tracklet/status-done.svg?raw";
import progress from "../../../../../assets/icons/tracklet/status-progress.svg?raw";
import todo from "../../../../../assets/icons/tracklet/status-todo.svg?raw";
import { Glyph } from "./glyph";

const SHAPES = [backlog, todo, progress, done, canceled];
const COLORS = ["backlog", "todo", "progress", "done", "canceled"] as const;

/** The colour token of a status kind; a kind this build does not know reads as "todo". */
export function statusColor(kind: number): `var(--t-status-${(typeof COLORS)[number]})` {
  return `var(--t-status-${COLORS[kind] ?? "todo"})`;
}

export function StatusIcon({
  kind,
  label,
  size = 14,
}: {
  kind: number;
  label?: string;
  size?: number;
}) {
  return <Glyph svg={SHAPES[kind] ?? todo} size={size} color={statusColor(kind)} label={label} />;
}
