const TABS: [Tab, string][] = [
  ["all", t("inbox.tab.all")],
  ["priority", t("inbox.tab.priority")],
  ["other", t("inbox.tab.other")],
];

import { useNavigate } from "@tanstack/react-router";
import {
  CheckCheck,
  Clock,
  Inbox as InboxIcon,
  ListFilter,
  Mail,
  MoreHorizontal,
  PanelLeft,
  Trash2,
} from "lucide-react";
import { useState } from "react";
import { errorMessage } from "@/api/errors";
import type { InboxItem } from "@/api/generated";
import { Avatar } from "@/components/tracklet/avatar";
import { EmptyState } from "@/components/tracklet/empty-state";
import { IconButton } from "@/components/tracklet/icon-button";
import { StatusIcon } from "@/components/tracklet/status-icon";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { shortcut } from "@/features/commands/keymap";
import { useScreenCommands } from "@/features/commands/store";
import { IssuePage } from "@/features/issue-detail/issue-page";
import { useListKeys } from "@/features/issues/use-list-keys";
/** The desktop's two panes: notifications on the left, the issue they are about on the right. */
import { EmbeddedHeader } from "@/features/shell/page-header";
import { useShell } from "@/features/shell/shell-state";
import { useWorkspace } from "@/features/workspace/context";
import { userName } from "@/features/workspace/lookups";
import { t } from "@/i18n";
import { agoShort, formatDate } from "@/lib/dates";
import { useTitle } from "@/lib/use-title";
import { describeNotification } from "./describe";
import { DocumentPreview } from "./document-preview";
import { admits, type InboxFilter, snoozeChoices } from "./filter";
import { InboxFilterChips, InboxFilterMenu } from "./filter-menu";
import { InboxOptions } from "./inbox-options";
import { KindBadge } from "./kind-badge";
import { keepRule, readRule, shownIn, type Tab } from "./priority";
import { useInbox } from "./use-inbox";

export function InboxPage({
  selected,
}: {
  /** The notification being read. */
  selected?: string;
}) {
  useTitle(t("nav.inbox"));
  const { slug } = useWorkspace();
  const navigate = useNavigate();
  const [tab, setTab] = useState<Tab>("all");
  const [unreadOnly, setUnreadOnly] = useState(false);
  const [snoozed, setSnoozed] = useState(false);
  const [oldestFirst, setOldestFirst] = useState(false);
  const [filter, setFilter] = useState<InboxFilter>({});
  const [filtering, setFiltering] = useState(false);
  const { lookups } = useWorkspace();
  const [rule, setRule] = useState(readRule);
  const inbox = useInbox(snoozed);
  const { toggleSidebar } = useShell();
  const all = inbox.query.data?.items ?? [];
  // The one being read stays while it is open, though reading it may take it off the list.
  const current = all.find((i) => i.id === selected);
  const listed = shownIn(all, { tab, unreadOnly, oldestFirst }, rule).filter((item) =>
    admits(item, filter, (i) => lookups.states.get(i.issue?.state_id ?? "")?.kind),
  );
  const items =
    current && !listed.includes(current)
      ? all.filter((i) => i === current || listed.includes(i))
      : listed;
  const select = (id: string | undefined) =>
    void navigate({ to: "/$slug/inbox", params: { slug }, search: { item: id }, replace: true });
  const open = (item: InboxItem) => {
    select(item.id);
    if (!item.read) inbox.markRead(item.id);
  };
  const [snoozing, setSnoozing] = useState<string | null>(null);
  const remove = (item: InboxItem) => {
    inbox.archive(item.id);
    if (item.id === selected) select(undefined);
  };
  // J and K move through the notifications, each shown as it is reached.
  useListKeys({
    move: (step) => {
      const at = items.findIndex((i) => i.id === selected);
      const next = items[at < 0 ? 0 : Math.min(items.length - 1, Math.max(0, at + step))];
      if (next) open(next);
    },
    open: () => {},
    peek: () => {},
    select: () => {},
    clear: () => select(undefined),
  });
  const read = all.filter((i) => i.read);
  useScreenCommands([
    {
      id: "inbox-filter",
      label: t("inbox.filter.command"),
      icon: ListFilter,
      ...shortcut("list", "fx::OpenFilter"),
      run: () => setFiltering(true),
    },
    ...(current
      ? [
          {
            id: "inbox-unread",
            label: current.read ? t("inbox.markUnread") : t("inbox.markRead"),
            icon: Mail,
            ...shortcut("inbox", "tracklet::InboxToggleUnread"),
            run: () => inbox.markRead(current.id, !current.read),
          },
          {
            id: "inbox-snooze",
            label: t("inbox.snoozeCommand"),
            icon: Clock,
            ...shortcut("inbox", "tracklet::InboxSnooze"),
            run: () => setSnoozing(current.id),
          },
          {
            id: "inbox-delete",
            label: t("inbox.delete"),
            icon: Trash2,
            ...shortcut("inbox", "tracklet::InboxDelete"),
            run: () => remove(current),
          },
        ]
      : []),
  ]);

  return (
    <div className="flex min-h-0 flex-1">
      <section
        aria-label={t("inbox.notifications")}
        className={`flex min-w-0 flex-col border-r border-subtle md:w-(--size-inbox-col-w) md:shrink-0 ${current ? "max-md:hidden" : "max-md:flex-1"}`}
      >
        <div className="flex h-(--size-header-h) shrink-0 items-center justify-between border-b border-subtle pr-2 pl-3.5">
          <span className="flex items-center gap-1">
            {/* The issue pane has the toggle in its header; a narrow window shows only the list. */}
            <IconButton
              label={t("header.toggleSidebar")}
              className="md:hidden"
              onClick={toggleSidebar}
            >
              <PanelLeft size={16} />
            </IconButton>
            <h1 className="font-medium text-fg">{t("nav.inbox")}</h1>
          </span>
          <span className="flex items-center">
            <DropdownMenu>
              <DropdownMenuTrigger
                aria-label={t("inbox.actions")}
                className="ui-button flex size-7 items-center justify-center rounded-full text-fg-tertiary hover:bg-popover-hover hover:text-fg"
              >
                <MoreHorizontal size={16} />
              </DropdownMenuTrigger>
              <DropdownMenuContent align="end" className="w-48">
                <DropdownMenuItem disabled={!inbox.query.data?.unread} onClick={inbox.markAllRead}>
                  <CheckCheck size={14} /> {t("inbox.markAllRead")}
                </DropdownMenuItem>
                <DropdownMenuItem
                  disabled={read.length === 0}
                  onClick={() => {
                    for (const item of read) inbox.archive(item.id);
                    select(undefined);
                  }}
                >
                  <Trash2 size={14} /> {t("inbox.deleteRead")}
                </DropdownMenuItem>
              </DropdownMenuContent>
            </DropdownMenu>
            <InboxFilterMenu
              value={filter}
              onChange={setFilter}
              open={filtering}
              onOpenChange={setFiltering}
            />
            <InboxOptions
              oldestFirst={oldestFirst}
              onOldestFirst={setOldestFirst}
              rule={rule}
              onRule={(next) => {
                keepRule(next);
                setRule(next);
              }}
              unreadOnly={unreadOnly}
              onUnreadOnly={setUnreadOnly}
              snoozed={snoozed}
              onSnoozed={setSnoozed}
            />
          </span>
        </div>
        <fieldset className="flex shrink-0 gap-1 px-3 pt-2">
          <legend className="sr-only">{t("inbox.tabs")}</legend>
          {TABS.map(([id, label]) => (
            <button
              key={id}
              type="button"
              aria-pressed={tab === id}
              onClick={() => setTab(id)}
              className="ui-button h-7 rounded-full border border-strong px-3 text-xs font-medium text-fg-tertiary hover:text-fg aria-pressed:border-transparent aria-pressed:bg-control-active aria-pressed:text-fg"
            >
              {label}
            </button>
          ))}
        </fieldset>
        <InboxFilterChips value={filter} onChange={setFilter} />
        <div className="min-h-0 flex-1 overflow-y-auto p-1.5">
          {inbox.query.error ? (
            <EmptyState title={t("inbox.loadFailed")}>{errorMessage(inbox.query.error)}</EmptyState>
          ) : !inbox.query.isPending && items.length === 0 ? (
            <EmptyState
              title={all.length === 0 ? t("inbox.empty") : t("inbox.nothingHere")}
              icon={<InboxIcon size={72} strokeWidth={0.75} />}
            />
          ) : (
            <ul>
              {items.map((item) => (
                <Row
                  key={item.id}
                  item={item}
                  selected={item.id === selected}
                  onOpen={() => open(item)}
                  onArchive={() => remove(item)}
                  snoozing={snoozing === item.id}
                  onSnoozing={(shown) => setSnoozing(shown ? item.id : null)}
                  onSnooze={(until) => {
                    inbox.snooze(item.id, until);
                    if (item.id === selected) select(undefined);
                  }}
                  onUnread={() => {
                    inbox.markRead(item.id, false);
                    if (item.id === selected) select(undefined);
                  }}
                />
              ))}
            </ul>
          )}
        </div>
      </section>
      <div className={`min-w-0 flex-1 flex-col ${current ? "flex" : "hidden md:flex"}`}>
        {current?.issue ? (
          <EmbeddedHeader value={true}>
            <IssuePage identifier={current.issue.identifier} />
          </EmbeddedHeader>
        ) : current?.document_id ? (
          <DocumentPreview key={current.document_id} documentId={current.document_id} />
        ) : (
          <EmptyState
            title={unreadText(inbox.query.data?.unread ?? 0)}
            icon={<InboxIcon size={64} strokeWidth={0.75} />}
          />
        )}
      </div>
    </div>
  );
}

const unreadText = (unread: number) =>
  unread === 0 ? t("inbox.noUnread") : t("inbox.unreadCount", { count: unread });

function Row({
  item,
  selected,
  onOpen,
  onArchive,
  onSnooze,
  onUnread,
  snoozing,
  onSnoozing,
}: {
  /** Whether the list of snoozes is open. */
  snoozing: boolean;
  onSnoozing: (open: boolean) => void;
  item: InboxItem;
  selected: boolean;
  onOpen: () => void;
  onArchive: () => void;
  onSnooze: (until: number | null) => void;
  onUnread: () => void;
}) {
  const { lookups } = useWorkspace();
  const who = userName(lookups, item.actor_id);
  const state = item.issue ? lookups.states.get(item.issue.state_id) : undefined;
  return (
    <li className="group relative">
      <button
        type="button"
        aria-current={selected || undefined}
        onClick={onOpen}
        className="flex h-[62px] w-full items-center gap-3 rounded-(--radius-item) px-3 text-left hover:bg-row-hover aria-[current]:bg-control-active"
      >
        <span className="relative flex shrink-0">
          <Avatar name={who} size={38} />
          <KindBadge kind={item.kind} />
        </span>
        <span className="flex min-w-0 flex-1 flex-col">
          <span
            className={`flex items-center gap-1.5 ${item.read ? "text-fg-tertiary" : "text-fg"}`}
          >
            {!item.read && (
              <span
                role="img"
                aria-label={t("inbox.unread")}
                className="size-2 shrink-0 rounded-full bg-brand"
              />
            )}
            <span className="truncate font-medium">
              {item.issue ? `${item.issue.identifier} ` : ""}
              {item.title}
            </span>
          </span>
          <span className="truncate text-fg-tertiary">
            {item.snoozed_until != null
              ? t("inbox.snoozedUntil", { date: formatDate(item.snoozed_until) })
              : describeNotification(item.kind, who)}
          </span>
        </span>
        <span className="flex shrink-0 flex-col items-end gap-1.5">
          {state ? <StatusIcon kind={state.kind} /> : <span className="size-3.5" />}
          <span className="text-xs text-fg-tertiary">{agoShort(item.created_at)}</span>
        </span>
      </button>
      <div className="absolute top-1 right-8 flex rounded-md bg-popover opacity-0 group-focus-within:opacity-100 group-hover:opacity-100 has-data-popup-open:opacity-100">
        <DropdownMenu open={snoozing} onOpenChange={onSnoozing}>
          <DropdownMenuTrigger
            aria-label={t("inbox.snooze")}
            className="ui-button flex size-7 items-center justify-center rounded-full text-fg-tertiary hover:bg-popover-hover hover:text-fg"
          >
            <Clock size={13} />
          </DropdownMenuTrigger>
          <DropdownMenuContent align="end" className="w-40">
            {item.snoozed_until != null && (
              <DropdownMenuItem onClick={() => onSnooze(null)}>
                {t("inbox.bringBack")}
              </DropdownMenuItem>
            )}
            {snoozeChoices(Date.now()).map((choice) => (
              <DropdownMenuItem key={choice.label} onClick={() => onSnooze(choice.at)}>
                {choice.label}
              </DropdownMenuItem>
            ))}
          </DropdownMenuContent>
        </DropdownMenu>
        {item.read && (
          <IconButton label={t("inbox.markUnread")} onClick={onUnread}>
            <Mail size={13} />
          </IconButton>
        )}
        <IconButton label={t("inbox.archive")} onClick={onArchive}>
          <Trash2 size={13} />
        </IconButton>
      </div>
    </li>
  );
}
