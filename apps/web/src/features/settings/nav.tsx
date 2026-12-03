/** The settings sidebar, which takes the place of the app's one. */
import { Link } from "@tanstack/react-router";
import {
  AppWindow,
  ArrowDownUp,
  Bell,
  Blocks,
  Bot,
  Building2,
  ChevronLeft,
  CircleUserRound,
  Code,
  CreditCard,
  FileText,
  GitBranch,
  Plug,
  SlidersHorizontal,
  Tag,
  UserPlus,
  Users,
  Webhook,
} from "lucide-react";
import { BILLING_PREVIEW } from "@/features/settings/billing/preview";
import { SidebarLink } from "@/features/shell/sidebar-link";
import { useWorkspace } from "@/features/workspace/context";
import { ADMIN } from "@/lib/roles";

const PERSONAL = [
  { to: "/$slug/settings/preferences", label: "Preferences", icon: SlidersHorizontal },
  { to: "/$slug/settings/profile", label: "Profile", icon: CircleUserRound },
  { to: "/$slug/settings/notifications", label: "Notifications", icon: Bell },
  { to: "/$slug/settings/connect", label: "Connect agents", icon: Plug },
  { to: "/$slug/settings/agents", label: "Agent actions", icon: Bot },
  { to: "/$slug/settings/connected-apps", label: "Connected apps", icon: AppWindow },
] as const;

const ISSUES = [
  { to: "/$slug/settings/labels", label: "Labels", icon: Tag },
  { to: "/$slug/settings/templates", label: "Templates", icon: FileText },
  { to: "/$slug/settings/import", label: "Import and export", icon: ArrowDownUp },
] as const;

const ADMINISTRATION = [
  { to: "/$slug/settings/workspace", label: "Workspace", icon: Building2, admin: false },
  { to: "/$slug/settings/teams", label: "Teams", icon: Users, admin: false },
  { to: "/$slug/settings/members", label: "Members", icon: UserPlus, admin: false },
  { to: "/$slug/settings/tokens", label: "API tokens", icon: Code, admin: false },
  { to: "/$slug/settings/connections", label: "Connections", icon: Blocks, admin: true },
  { to: "/$slug/settings/github", label: "GitHub", icon: GitBranch, admin: true },
  { to: "/$slug/settings/webhooks", label: "Webhooks", icon: Webhook, admin: true },
] as const;

const BILLING = { to: "/$slug/settings/billing", label: "Billing", icon: CreditCard } as const;

export function SettingsNav() {
  const { slug, directory } = useWorkspace();
  const admin = directory.me.role >= ADMIN;
  const groups = [
    { title: null, pages: PERSONAL },
    { title: "Issues", pages: ISSUES },
    {
      title: "Administration",
      pages: [
        ...ADMINISTRATION.filter((p) => admin || !p.admin),
        ...(BILLING_PREVIEW ? [BILLING] : []),
      ],
    },
  ];
  return (
    <nav
      aria-label="Settings"
      className="flex h-full w-(--size-sidebar-w) shrink-0 flex-col overflow-y-auto bg-window pt-3.5 pb-2"
    >
      <Link
        to="/$slug/my-issues"
        params={{ slug }}
        className="mx-3.5 mb-3 flex h-(--size-sidebar-item-h) shrink-0 items-center gap-2 rounded-md px-1.5 text-fg-secondary hover:bg-row-hover"
      >
        <ChevronLeft size={16} className="text-fg-meta" />
        Back to app
      </Link>
      {groups.map((group) => (
        <div key={group.title ?? "personal"} className="flex flex-col">
          {group.title && (
            <h2 className="mx-3.5 mt-2 flex h-7 items-center px-1.5 text-xs font-medium text-fg-meta">
              {group.title}
            </h2>
          )}
          {group.pages.map((page) => (
            <SidebarLink
              key={page.to}
              to={page.to}
              params={{ slug }}
              label={page.label}
              icon={<page.icon size={16} />}
            />
          ))}
        </div>
      ))}
    </nav>
  );
}
