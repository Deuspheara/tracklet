import { SmilePlus } from "lucide-react";
import { useState } from "react";
import type { ReactionCount } from "@/api/generated";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";
import { t } from "@/i18n";

const CHOICES = ["👍", "👎", "❤️", "🎉", "😄", "👀", "🚀", "✅"];

/** The reactions on something, and the button to add one. */
export function Reactions({
  reactions,
  onToggle,
}: {
  reactions: ReactionCount[];
  onToggle: (emoji: string) => void;
}) {
  const [open, setOpen] = useState(false);
  return (
    <div className="flex flex-wrap items-center gap-1.5">
      {reactions.map((r) => (
        <button
          key={r.emoji}
          type="button"
          aria-pressed={r.mine}
          aria-label={`${r.emoji} ${r.count}`}
          onClick={() => onToggle(r.emoji)}
          className="ui-button flex h-6 items-center gap-1 rounded-full border border-subtle px-2 text-xs text-fg-secondary aria-pressed:border-brand aria-pressed:bg-brand-soft"
        >
          <span>{r.emoji}</span>
          {r.count}
        </button>
      ))}
      <Popover open={open} onOpenChange={setOpen}>
        <PopoverTrigger
          aria-label={t("issue.addReaction")}
          className="ui-button flex size-7 items-center justify-center rounded-full text-fg-tertiary hover:bg-row-hover hover:text-fg"
        >
          <SmilePlus size={16} />
        </PopoverTrigger>
        <PopoverContent align="start" className="w-auto flex-row gap-0.5 p-1">
          {CHOICES.map((emoji) => (
            <button
              key={emoji}
              type="button"
              onClick={() => {
                onToggle(emoji);
                setOpen(false);
              }}
              className="size-8 rounded-(--radius-item) text-base hover:bg-popover-hover"
            >
              {emoji}
            </button>
          ))}
        </PopoverContent>
      </Popover>
    </div>
  );
}
