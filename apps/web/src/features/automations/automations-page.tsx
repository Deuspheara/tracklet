/** Everything that happens by itself, in one place: a team's rules, then agents and webhooks. */

import { Link, useNavigate } from "@tanstack/react-router";
import { Select } from "@/components/tracklet/form";
import { List, Section, Setting } from "@/components/tracklet/page";
import { RecurringSection } from "@/features/recurring/recurring-section";
import { SettingsPage } from "@/features/settings/settings-page";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { ADMIN } from "@/lib/roles";
import { Overview } from "./overview";
import { TeamRules } from "./team-rules";

export function AutomationsPage({ teamKey }: { teamKey?: string | undefined }) {
  const { slug, directory, lookups } = useWorkspace();
  const navigate = useNavigate();
  const team = lookups.teamsByKey.get(teamKey?.toUpperCase() ?? "") ?? directory.teams[0];
  const link = "text-link underline";
  return (
    <SettingsPage title={t("automations.title")}>
      <p className="text-fg-secondary">{t("automations.description")}</p>
      {team && (
        <>
          {directory.teams.length > 1 && (
            <div className="flex items-center gap-2 text-fg-secondary">
              <span aria-hidden>{t("automations.team")}</span>
              <Select
                aria-label={t("automations.team")}
                value={team.key}
                onChange={(e) =>
                  void navigate({
                    to: "/$slug/settings/automations",
                    params: { slug },
                    search: { team: e.target.value },
                  })
                }
              >
                {directory.teams.map((each) => (
                  <option key={each.id} value={each.key}>
                    {each.name}
                  </option>
                ))}
              </Select>
            </div>
          )}
          <Overview key={`overview-${team.id}`} teamId={team.id} />
          <TeamRules key={team.id} teamId={team.id} editable={directory.me.role >= ADMIN} />
          <RecurringSection teamId={team.id} editable={directory.me.role >= 1} />
        </>
      )}
      <Section title={t("automations.agents")}>
        <List empty="">
          {[
            <Setting key="agents" title={t("automations.agents.line")}>
              <Link to="/$slug/settings/agents" params={{ slug }} className={link}>
                {t("automations.agents.open")}
              </Link>
            </Setting>,
            <Setting key="webhooks" title={t("automations.elsewhere")}>
              <Link to="/$slug/settings/webhooks" params={{ slug }} className={link}>
                {t("automations.webhooks")}
              </Link>
            </Setting>,
          ]}
        </List>
      </Section>
    </SettingsPage>
  );
}
