/** The settings sidebar, which takes the place of the app's one. */

import { Link, useLocation } from "@tanstack/react-router";
import {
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
  SlidersHorizontal,
  Tag,
  UserPlus,
  Users,
  Zap,
} from "lucide-react";
import { useBillingStatus } from "@/features/settings/billing/account";
import { BILLING_PREVIEW } from "@/features/settings/billing/preview";
import { SidebarLink } from "@/features/shell/sidebar-link";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";

const PERSONAL = [
  { to: "/$slug/settings/preferences", label: t("settings.preferences"), icon: SlidersHorizontal },
  { to: "/$slug/settings/profile", label: t("settings.profile"), icon: CircleUserRound },
  { to: "/$slug/settings/notifications", label: t("settings.notifications"), icon: Bell },
] as const;

const ACCESS = [
  { to: "/$slug/settings/agents", label: t("settings.agentActions"), icon: Bot },
  { to: "/$slug/settings/tokens", label: t("settings.apiTokens"), icon: Code },
] as const;

const SPACE = [
  { to: "/$slug/settings/workspace", label: t("settings.general"), icon: Building2 },
  { to: "/$slug/settings/teams", label: t("nav.teams"), icon: Users },
  { to: "/$slug/settings/members", label: t("nav.members"), icon: UserPlus },
] as const;

const ISSUES = [
  { to: "/$slug/settings/automations", label: t("automations.title"), icon: Zap },
  { to: "/$slug/settings/labels", label: t("nav.labels"), icon: Tag },
  { to: "/$slug/settings/templates", label: t("settings.templates"), icon: FileText },
  { to: "/$slug/settings/import", label: t("settings.import"), icon: ArrowDownUp },
] as const;

/** Everyone's: what the page offers depends on the role. */
const INTEGRATIONS = [
  { to: "/$slug/settings/connections", label: t("settings.connections"), icon: Blocks },
] as const;

/** The pages reached from Connections, which keeps its row lit on them. */
const UNDER_CONNECTIONS = /\/settings\/(connections\/|github|webhooks|connect$|connected-apps)/;

const BILLING = {
  to: "/$slug/settings/billing",
  label: t("settings.billing"),
  icon: CreditCard,
} as const;

export function SettingsNav() {
  const { slug } = useWorkspace();
  const under = UNDER_CONNECTIONS.test(useLocation({ select: (l) => l.pathname }));
  // Billing is the account's own, whatever the role; the preview is of the workspace's.
  const billed = useBillingStatus().data?.enabled && !BILLING_PREVIEW;
  const groups = [
    { title: t("settings.account"), pages: billed ? [BILLING, ...PERSONAL] : PERSONAL },
    { title: t("settings.agentsAccess"), pages: ACCESS },
    { title: t("settings.workspace"), pages: BILLING_PREVIEW ? [...SPACE, BILLING] : SPACE },
    { title: t("settings.issues"), pages: ISSUES },
    { title: t("settings.integrations"), pages: INTEGRATIONS },
  ];
  return (
    <nav
      aria-label={t("settings.title")}
      className="flex h-full w-(--size-sidebar-w) shrink-0 flex-col overflow-y-auto bg-window pt-3.5 pb-2"
    >
      <Link
        to="/$slug/my-issues"
        params={{ slug }}
        className="mx-3.5 mb-3 flex h-(--size-sidebar-item-h) shrink-0 items-center gap-2 rounded-(--radius-item) px-1.5 text-fg-secondary hover:bg-row-hover"
      >
        <ChevronLeft size={16} className="text-fg-meta" />
        {t("settings.backToApp")}
      </Link>
      {groups.map((group) => (
        <div key={group.title} className="flex flex-col">
          <h2 className="mx-3.5 mt-2 flex h-7 items-center px-1.5 text-xs font-medium text-fg-meta">
            {group.title}
          </h2>
          {group.pages.map((page) => (
            <SidebarLink
              key={page.to}
              to={page.to}
              params={{ slug }}
              label={page.label}
              icon={<page.icon size={16} />}
              {...(under && page.to === "/$slug/settings/connections"
                ? { "data-status": "active" }
                : {})}
            />
          ))}
        </div>
      ))}
    </nav>
  );
}
