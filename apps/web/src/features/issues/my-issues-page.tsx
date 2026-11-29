import { useNavigate } from "@tanstack/react-router";
import { Bell, History, PenLine, UserRound } from "lucide-react";
import { z } from "zod";
import { ActivityFeed } from "@/features/activity/activity-feed";
import { useScreenCommands } from "@/features/commands/store";
import { PageHeader } from "@/features/shell/page-header";
import { useWorkspace } from "@/features/workspace/context";
import { FilteredIssueList } from "./filtered-list";
import type { IssueFilters } from "./queries";
import { TabBar } from "./tab-bar";
import { ViewToggle } from "./view-toggle";

type MyTab = "assigned" | "created" | "subscribed" | "activity";

const TABS = [
  { tab: "assigned", label: "Assigned", icon: <UserRound size={13} /> },
  { tab: "created", label: "Created", icon: <PenLine size={13} /> },
  { tab: "subscribed", label: "Subscribed", icon: <Bell size={13} /> },
  { tab: "activity", label: "Activity", icon: <History size={13} /> },
] as const;

const LISTS: Record<
  Exclude<MyTab, "activity">,
  { base: (me: string) => IssueFilters; empty: string }
> = {
  assigned: { base: (me) => ({ assignee: me }), empty: "Nothing is assigned to you" },
  created: { base: (me) => ({ creator: me }), empty: "You have not created any issue" },
  subscribed: { base: () => ({ subscribed: true }), empty: "You follow no issue" },
};

function Page({ tab }: { tab: MyTab }) {
  const { slug, me } = useWorkspace();
  const navigate = useNavigate();
  // 1 to 4 choose a tab, as on the desktop.
  useScreenCommands(
    TABS.map((t, i) => ({
      id: `tab-${t.tab}`,
      label: `Show ${t.label.toLowerCase()} issues`,
      bind: [String(i + 1)],
      hidden: true,
      run: () =>
        void navigate({ to: "/$slug/my-issues", params: { slug }, search: { tab: t.tab } }),
    })),
  );
  return (
    <>
      <PageHeader crumbs={["My issues"]} actions={<ViewToggle />} />
      <TabBar
        tabs={TABS.map((t) => ({
          label: t.label,
          icon: t.icon,
          selected: t.tab === tab,
          link: { to: "/$slug/my-issues", params: { slug }, search: { tab: t.tab } },
        }))}
      />
      {tab === "activity" ? (
        <ActivityFeed />
      ) : (
        <FilteredIssueList key={tab} savable base={LISTS[tab].base(me)} empty={LISTS[tab].empty} />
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
