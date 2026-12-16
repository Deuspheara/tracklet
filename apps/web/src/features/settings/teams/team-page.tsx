import { Link } from "@tanstack/react-router";
import { update, useWrite } from "@/api/records";
import { EmptyState } from "@/components/tracklet/empty-state";
import { EditableText } from "@/components/tracklet/form";
import { List, Section, Setting } from "@/components/tracklet/page";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { ADMIN } from "@/lib/roles";
import { SettingsPage } from "../settings-page";
import { StatusesSection } from "./statuses-section";
import { TeamMembersSection } from "./team-members-section";
import { WorkflowSection } from "./workflow-section";

export function TeamSettingsPage({ teamKey }: { teamKey: string }) {
  const { slug, directory, lookups } = useWorkspace();
  const { send } = useWrite();
  const team = lookups.teamsByKey.get(teamKey.toUpperCase());
  if (!team) {
    return (
      <EmptyState title={t("admin.team.notFound")}>
        <Link to="/$slug/settings/teams" params={{ slug }} className="text-link underline">
          {t("admin.teams.all")}
        </Link>
      </EmptyState>
    );
  }
  const admin = directory.me.role >= ADMIN;
  const member = directory.me.role >= 1;
  return (
    <SettingsPage key={team.id} title={team.name} crumbs={[t("nav.teams")]}>
      <Section title={t("admin.general")}>
        <List empty="">
          {[
            <Setting key="name" title={t("common.name")}>
              <EditableText
                aria-label={t("admin.team.name")}
                className="w-64"
                disabled={!admin}
                value={team.name}
                onSave={(name) => send(update("team", team.id, { name }))}
              />
            </Setting>,
            <Setting
              key="key"
              title={t("admin.team.key")}
              description={t("admin.team.key.description")}
            >
              <span className="font-mono text-xs text-fg-secondary">{team.key}</span>
            </Setting>,
          ]}
        </List>
      </Section>
      <StatusesSection teamId={team.id} editable={member} />
      <TeamMembersSection team={team} editable={admin} />
      <WorkflowSection teamId={team.id} editable={admin} />
      <Section title={t("automations.title")}>
        <List empty="">
          {[
            <Setting
              key="automations"
              title={t("automations.teamLink")}
              description={t("automations.teamLink.description")}
            >
              <Link
                to="/$slug/settings/automations"
                params={{ slug }}
                search={{ team: team.key }}
                className="text-link underline"
              >
                {t("automations.teamLink.open")}
              </Link>
            </Setting>,
          ]}
        </List>
      </Section>
    </SettingsPage>
  );
}
