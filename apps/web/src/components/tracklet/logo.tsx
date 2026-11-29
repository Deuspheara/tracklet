import { Check } from "lucide-react";

/** The square workspace mark of the sidebar. */
export function WorkspaceMark({ size = 20 }: { size?: number }) {
  return (
    <span
      aria-hidden
      className="inline-flex shrink-0 items-center justify-center rounded-[5px] bg-brand text-brand-fg"
      style={{ width: size, height: size }}
    >
      <Check size={size * 0.65} strokeWidth={3} />
    </span>
  );
}

/** A team's lettered square. */
export function TeamMark({
  name,
  color,
  size = 22,
}: {
  name: string;
  color: string;
  size?: number;
}) {
  return (
    <span
      aria-hidden
      className="inline-flex shrink-0 items-center justify-center rounded-[5px] font-medium text-white"
      style={{ width: size, height: size, background: color, fontSize: size * 0.5 }}
    >
      {(name[0] ?? "?").toUpperCase()}
    </span>
  );
}
