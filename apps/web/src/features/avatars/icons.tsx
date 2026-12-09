import { cn } from "cn";
import { Box } from "lucide-react";
import type { ProjectRef } from "@/api/generated";
import {
  defaultProjectIcon,
  isProjectIcon,
  type ProjectIconName,
  projectTones,
} from "@/lib/avatar";
import { ICON_PATHS } from "./icon-paths";

/** What the server resolved for a project; older servers send none and the id decides. */
export const iconOf = (project: ProjectRef): ProjectIconName => {
  const icon = (project as ProjectRef & { icon?: string }).icon;
  return isProjectIcon(icon) ? icon : defaultProjectIcon(project.id);
};

/** A glyph, white or in the colour around it. */
export function Glyph256({
  name,
  size,
  className,
}: {
  name: ProjectIconName;
  size: number;
  className?: string;
}) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 256 256"
      aria-hidden
      className={cn("shrink-0", className)}
    >
      <path fill="currentColor" d={ICON_PATHS[name]} />
    </svg>
  );
}

/** A project's icon: a white glyph on a tile in the project's colour. */
export function ProjectIcon({
  project,
  size = 16,
  icon,
  color,
}: {
  project?: ProjectRef;
  size?: number;
  /** Overrides, for the preview in a picker. */
  icon?: ProjectIconName;
  color?: string;
}) {
  const shown = icon ?? (project ? iconOf(project) : undefined);
  if (!shown) return <Box size={size} aria-hidden className="shrink-0 text-fg-quaternary" />;
  return (
    <span
      aria-hidden
      className="inline-flex shrink-0 items-center justify-center text-white"
      style={{
        width: size,
        height: size,
        borderRadius: size * 0.3,
        background: projectTones(color ?? project?.color ?? "#5f64d5"),
      }}
    >
      <Glyph256 name={shown} size={Math.round(size * 0.66)} />
    </span>
  );
}
