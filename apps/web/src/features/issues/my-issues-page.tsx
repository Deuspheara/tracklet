import { useNavigate } from "@tanstack/react-router";
import { Bell, History, PenLine, UserRound } from "lucide-react";
import { useState } from "react";
import { z } from "zod";
import { ActivityFeed } from "@/features/activity/activity-feed";
import { shortcut } from "@/features/commands/keymap";
import { useScreenCommands } from "@/features/commands/store";
import type { Who } from "@/features/journal/api";
import { useJournalShown } from "@/features/journal/flag";
import { Journal } from "@/features/journal/journal";
import { PageHeader } from "@/features/shell/page-header";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { FilteredIssueList } from "./filtered-list";
import type { IssueFilters } from "./queries";
import { type Tab, TabBar } from "./tab-bar";

type MyTab = "assigned" | "created" | "subscribed" | "activity";

const TABS = [
  {
    tab: "assigned",
    label: t("my.assigned"),
    icon: <UserRound size={13} />,
    show: t("my.showAssigned"),
  },
  {
    tab: "created",
    label: t("my.created"),
    icon: <PenLine size={13} />,
    show: t("my.showCreated"),
  },
  {
    tab: "subscribed",
    label: t("my.subscribed"),
    icon: <Bell size={13} />,
    show: t("my.showSubscribed"),
  },
  {
    tab: "activity",
    label: t("my.activity"),
    icon: <History size={13} />,
    show: t("my.showActivity"),
  },
] as const;

const LISTS: Record<
  Exclude<MyTab, "activity">,
  { base: (me: string) => IssueFilters; empty: string }
> = {
  assigned: { base: (me) => ({ assignee: me }), empty: t("my.noAssigned") },
  created: { base: (me) => ({ creator: me }), empty: t("my.noCreated") },
  subscribed: { base: () => ({ subscribed: true }), empty: t("my.noSubscribed") },
};

function Page({ tab }: { tab: MyTab }) {
  const { slug, me } = useWorkspace();
  const navigate = useNavigate();
  const journal = useJournalShown();
  const [who, setWho] = useState<Who>("all");
  // 1 to 4 choose a tab, as on the desktop.
  useScreenCommands(
    TABS.map((item, i) => ({
      id: `tab-${item.tab}`,
      label: item.show,
      bind: shortcut("myIssues", `tracklet::MyTab${(i + 1) as 1 | 2 | 3 | 4}`).bind,
      hidden: true,
      run: () =>
        void navigate({ to: "/$slug/my-issues", params: { slug }, search: { tab: item.tab } }),
    })),
  );
  const tabs: Tab[] = TABS.map((item) => ({
    label: item.label,
    icon: item.icon,
    selected: item.tab === tab,
    link: { to: "/$slug/my-issues", params: { slug }, search: { tab: item.tab } },
  }));
  return (
    <>
      <PageHeader crumbs={[t("my.title")]} />
      {tab === "activity" ? (
        <>
          <TabBar tabs={tabs} />
          {journal ? <Journal who={who} onWho={setWho} mine /> : <ActivityFeed />}
        </>
      ) : (
        <FilteredIssueList
          key={tab}
          tabs={tabs}
          savable
          base={LISTS[tab].base(me)}
          empty={LISTS[tab].empty}
        />
      )}
    </>
  );
}

export const MyIssuesPage = {
  Component: Page,
  /** The address parameters of this page beyond the list's. */
  search: {
    tab: z.enum(["assigned", "created", "subscribed", "activity"]).optional().catch(undefined),
  },
};
