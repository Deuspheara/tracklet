/** Settings → Connections: the tools and agents this workspace is joined to, in one place. */

import { useQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import {
  AppWindow,
  Blocks,
  Bot,
  Bug,
  GitBranch,
  type LucideIcon,
  MessageSquare,
  Webhook,
} from "lucide-react";
import type { ReactNode } from "react";
import { errorMessage } from "@/api/errors";
import { listConnectedAppsOptions } from "@/api/generated/@tanstack/react-query.gen";
import githubMark from "@/assets/brands/github-invertocat.svg?no-inline";
import { List, Row, Section } from "@/components/tracklet/page";
import { buttonVariants } from "@/components/ui/button";
import { useWorkspace } from "@/features/workspace/context";
import { type Key, language, t, translate } from "@/i18n";
import { MESSAGES } from "@/i18n/messages.gen";
import { ADMIN } from "@/lib/roles";
import { adminQueries } from "../admin-api";
import { SettingsPage } from "../settings-page";

/** A connector's one line about what it does here; the server's own words for one we do not know. */
function lineOf({ id, summary }: { id: string; summary: string }): string {
  const key = `connections.line.${id}`;
  return Object.hasOwn(MESSAGES.en, key)
    ? translate(language, key as Key)
    : summaryOf({ id, summary });
}

/**
 * A connector's line about itself. The server writes it in English, which is shown to English
 * readers as sent; others read our translation, when we have one.
 */
export function summaryOf({ id, summary }: { id: string; summary: string }, to = language): string {
  const key = `integrations.summary.${id}`;
  if (to === "en" || !Object.hasOwn(MESSAGES[to], key)) return summary;
  return translate(to, key as Key);
}

/** GitHub's official mark, black or white by theme as its rules ask. */
function GitHubMark() {
  return <img src={githubMark} alt="" width={16} height={16} className="size-4 dark:invert" />;
}

/** Neutral icons: a brand's own mark waits until its rules are read and allow it. */
const ICONS: Record<string, LucideIcon> = {
  gitlab: GitBranch,
  sentry: Bug,
  slack: MessageSquare,
  teams: MessageSquare,
};

/** The test connector of development servers, never offered to people. */
const HIDDEN = "standin";

type Standing = "none" | "connected" | "lost";

/** One thing to join: what it is, what it does, and the one thing to press. */
function Entry({
  icon: Icon,
  mark,
  name,
  line,
  standing = "none",
  action,
  to,
  provider,
}: {
  icon: LucideIcon;
  /** A brand's own mark, shown in place of the icon. */
  mark?: ReactNode;
  name: string;
  line: string;
  standing?: Standing;
  action?: string;
  to: "github" | "webhooks" | "connect" | "connected-apps" | "connections/$provider";
  provider?: string;
}) {
  const { slug } = useWorkspace();
  const word = standing === "none" ? (action ?? t("connections.connect")) : t("connections.manage");
  return (
    <Row className="flex-nowrap py-3">
      <span className="flex size-8 shrink-0 items-center justify-center rounded-md border border-subtle bg-control text-fg-secondary">
        {mark ?? <Icon size={16} aria-hidden />}
      </span>
      <span className="min-w-0 flex-1">
        <span className="flex items-center gap-2">
          <span className="truncate font-medium text-fg">{name}</span>
          {standing === "connected" && (
            <span className="shrink-0 rounded-full border border-strong px-2 text-xs text-fg-secondary">
              {t("connections.connected")}
            </span>
          )}
          {standing === "lost" && (
            <span className="shrink-0 rounded-full border border-strong px-2 text-xs text-danger">
              {t("connections.lost")}
            </span>
          )}
        </span>
        <span className="block text-xs text-fg-tertiary">{line}</span>
      </span>
      <Link
        to={`/$slug/settings/${to}`}
        params={{ slug, provider: provider ?? "" }}
        className={buttonVariants({ variant: "outline", size: "sm" })}
      >
        {word} <span className="sr-only">{name}</span>
      </Link>
    </Row>
  );
}

/** The products and addresses, which admins alone set up. */
function Tools() {
  const { id: ws } = useWorkspace();
  const query = useQuery(adminQueries.connectors(ws));
  const hooks = useQuery(adminQueries.webhooks(ws)).data;
  const list = query.data;
  if (query.error)
    return (
      <p role="alert" className="text-danger">
        {errorMessage(query.error)}
      </p>
    );
  if (!list) return null;
  const standing = (c: { connections: number; revoked: number }): Standing =>
    c.revoked > 0 ? "lost" : c.connections > 0 ? "connected" : "none";
  return (
    <Section title={t("connections.tools")}>
      <List empty="">
        {[
          ...list.connectors
            .filter((c) => c.connector.id !== HIDDEN)
            .map((c) => (
              <Entry
                key={c.connector.id}
                icon={ICONS[c.connector.id] ?? Blocks}
                mark={c.connector.id === "github" ? <GitHubMark /> : undefined}
                name={c.connector.name}
                line={lineOf(c.connector)}
                standing={standing(c)}
                to={c.connector.page === "github" ? "github" : "connections/$provider"}
                provider={c.connector.id}
              />
            )),
          <Entry
            key="webhooks"
            icon={Webhook}
            name={t("settings.webhooks")}
            line={t("connections.line.webhooks")}
            standing={hooks?.webhooks.length ? "connected" : "none"}
            action={t("connections.add")}
            to="webhooks"
          />,
        ]}
      </List>
    </Section>
  );
}

export function ConnectionsPage() {
  const { id: ws, directory } = useWorkspace();
  const apps = (useQuery(listConnectedAppsOptions()).data ?? []).filter(
    (a) => a.workspace_id === ws,
  );
  const agents = directory.users.some((u) => u.is_agent);
  return (
    <SettingsPage title={t("settings.connections")} description={t("connections.description")}>
      {directory.me.role >= ADMIN && <Tools />}
      <Section title={t("connections.agents")}>
        <List empty="">
          {[
            <Entry
              key="connect"
              icon={Bot}
              name={t("connections.yourAgents")}
              line={t("connections.line.agents")}
              standing={agents ? "connected" : "none"}
              to="connect"
            />,
          ]}
        </List>
      </Section>
      {apps.length > 0 && (
        <Section title={t("connections.apps")}>
          <List empty="">
            {apps.map((app) => (
              <Entry
                key={app.id}
                icon={AppWindow}
                name={app.name}
                line={t("connections.line.app")}
                standing="connected"
                to="connected-apps"
              />
            ))}
          </List>
        </Section>
      )}
    </SettingsPage>
  );
}
