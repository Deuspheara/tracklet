import { cn } from "cn";
import { CircleUserRound } from "lucide-react";
import { avatarColor } from "@/lib/colors";

/** Initial-letter avatar: round for people, rounded square for agents. */
export function Avatar({
  name,
  agent = false,
  size = 18,
  className,
}: {
  name: string;
  agent?: boolean;
  size?: number;
  className?: string;
}) {
  return (
    <span
      role="img"
      aria-label={agent ? `${name} (agent)` : name}
      title={name}
      className={cn(
        "inline-flex shrink-0 select-none items-center justify-center font-medium text-white",
        className,
      )}
      style={{
        width: size,
        height: size,
        borderRadius: agent ? size * 0.28 : "50%",
        background: avatarColor(name),
        fontSize: Math.max(10, size * 0.5),
        lineHeight: 1,
      }}
    >
      {(name.trim()[0] ?? "?").toUpperCase()}
    </span>
  );
}

/** Where an assignee would be, when there is none. */
export function NoAvatar({ size = 18 }: { size?: number }) {
  return (
    <CircleUserRound
      size={size}
      strokeWidth={1.5}
      className="shrink-0 text-fg-quaternary"
      aria-label="Unassigned"
      role="img"
    />
  );
}
