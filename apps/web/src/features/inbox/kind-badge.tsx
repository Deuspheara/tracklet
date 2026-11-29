/** What happened, as a small mark on the avatar of who did it. */
import { AtSign, Bell, CircleCheck, FileText, MessageSquare, Smile, UserPlus } from "lucide-react";

/** By `InboxItem.kind`. */
const ICONS: Record<number, typeof Bell> = {
  0: UserPlus,
  1: AtSign,
  2: CircleCheck,
  3: MessageSquare,
  4: Bell,
  6: Smile,
  7: FileText,
};

export function KindBadge({ kind }: { kind: number }) {
  const Icon = ICONS[kind] ?? Bell;
  return (
    <span
      className="absolute -right-0.5 -bottom-0.5 flex size-4 items-center justify-center rounded-full border border-canvas bg-popover text-fg-secondary"
      aria-hidden
    >
      <Icon size={9} strokeWidth={2.5} />
    </span>
  );
}
