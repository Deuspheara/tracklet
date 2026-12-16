/** The person's chats, beside the one that is open. */

import { Link } from "@tanstack/react-router";
import { MessagesSquare, SquarePen } from "lucide-react";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { type ChatSummary, isGoing } from "./api";

const DAY = 86_400_000;

/** Chats under when they were last used. */
function grouped(chats: ChatSummary[], now: number) {
  const today = new Date(now).setHours(0, 0, 0, 0);
  const groups = [
    { title: t("agent.today"), from: today },
    { title: t("agent.lastWeek"), from: today - 6 * DAY },
    { title: t("agent.earlier"), from: 0 },
  ];
  let until = Number.POSITIVE_INFINITY;
  return groups.flatMap(({ title, from }) => {
    const held = chats.filter((c) => c.used_at >= from && c.used_at < until);
    until = from;
    return held.length ? [{ title, chats: held }] : [];
  });
}

const ROW =
  "flex h-8 items-center gap-2 rounded-(--radius-item) px-2.5 text-fg-secondary hover:bg-row-hover aria-[current=page]:bg-sidebar-active aria-[current=page]:text-fg";

export function History({ chats, open }: { chats: ChatSummary[]; open?: string }) {
  const { slug } = useWorkspace();
  const to = { to: "/$slug/agent", params: { slug } } as const;
  return (
    <nav
      aria-label={t("agent.chats")}
      className="flex w-60 shrink-0 flex-col gap-3 overflow-y-auto border-r border-subtle p-2 max-lg:hidden"
    >
      <Link
        {...to}
        search={{}}
        activeOptions={{ includeSearch: true, explicitUndefined: true }}
        aria-current={open ? undefined : "page"}
        className={ROW}
      >
        <SquarePen size={15} aria-hidden />
        {t("agent.newChat")}
      </Link>
      {grouped(chats, Date.now()).map((group) => (
        <div key={group.title} className="flex flex-col">
          <h2 className="px-2.5 pb-1 text-xs font-medium text-fg-tertiary">{group.title}</h2>
          {group.chats.map((chat) => (
            <Link
              key={chat.id}
              {...to}
              search={{ chat: chat.id }}
              aria-current={chat.id === open ? "page" : undefined}
              title={chat.title}
              className={ROW}
            >
              <span className="min-w-0 flex-1 truncate">{chat.title}</span>
              {isGoing(chat.status) && (
                <span
                  role="img"
                  aria-label={
                    chat.status === "waiting" ? t("agent.waitingForYou") : t("agent.answering")
                  }
                  className={`size-2 shrink-0 rounded-full ${chat.status === "waiting" ? "bg-warn" : "animate-pulse bg-brand"}`}
                />
              )}
            </Link>
          ))}
        </div>
      ))}
    </nav>
  );
}

/** The same chats where there is no room for them beside the conversation. */
export function HistoryMenu({ chats }: { chats: ChatSummary[] }) {
  const { slug } = useWorkspace();
  if (!chats.length) return null;
  return (
    <DropdownMenu>
      <DropdownMenuTrigger
        aria-label={t("agent.chats")}
        className="ui-button flex size-7 items-center justify-center rounded-full text-fg-tertiary hover:bg-row-hover hover:text-fg lg:hidden"
      >
        <MessagesSquare size={15} />
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" className="max-h-80 w-72">
        {chats.map((chat) => (
          <DropdownMenuItem
            key={chat.id}
            render={<Link to="/$slug/agent" params={{ slug }} search={{ chat: chat.id }} />}
          >
            <span className="truncate">{chat.title}</span>
          </DropdownMenuItem>
        ))}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
