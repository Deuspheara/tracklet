/** What the inbox lists, and the rule behind its Priority tab. */
import { SlidersHorizontal } from "lucide-react";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";
import { Switch } from "@/components/ui/switch";
import { KINDS, type Rule } from "./priority";

export function InboxOptions({
  rule,
  onRule,
  unreadOnly,
  onUnreadOnly,
  snoozed,
  onSnoozed,
  oldestFirst,
  onOldestFirst,
}: {
  oldestFirst: boolean;
  onOldestFirst: (on: boolean) => void;
  rule: Rule;
  onRule: (rule: Rule) => void;
  unreadOnly: boolean;
  onUnreadOnly: (on: boolean) => void;
  snoozed: boolean;
  onSnoozed: (on: boolean) => void;
}) {
  const row = (label: string, checked: boolean, change: (on: boolean) => void) => (
    <div key={label} className="flex items-center justify-between">
      <span className="text-fg-secondary">{label}</span>
      <Switch aria-label={label} checked={checked} onCheckedChange={change} />
    </div>
  );
  return (
    <Popover>
      <PopoverTrigger
        aria-label="Inbox options"
        className="flex size-7 items-center justify-center rounded-md text-fg-tertiary hover:bg-popover-hover hover:text-fg"
      >
        <SlidersHorizontal size={15} />
      </PopoverTrigger>
      <PopoverContent align="end" className="w-64 gap-2 p-3">
        {row("Unread only", unreadOnly, onUnreadOnly)}
        {row("Show snoozed", snoozed, onSnoozed)}
        {row("Oldest first", oldestFirst, onOldestFirst)}
        <h2 className="mt-1 border-t border-subtle pt-2 text-xs font-medium text-fg-tertiary">
          Priority holds
        </h2>
        {KINDS.map(([kind, label]) =>
          row(label, rule.kinds.includes(kind), (on) =>
            onRule({
              ...rule,
              kinds: on ? [...rule.kinds, kind] : rule.kinds.filter((k) => k !== kind),
            }),
          ),
        )}
        {row("Also from agents", rule.agents, (agents) => onRule({ ...rule, agents }))}
        {row("Anything urgent", rule.urgent, (urgent) => onRule({ ...rule, urgent }))}
      </PopoverContent>
    </Popover>
  );
}
