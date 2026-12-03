/**
 * Which of a connector's resources each team takes: all of them unless a team chooses
 * (repositories), or none unless it chooses (Slack's channels, Sentry's projects).
 */
import { List, Row, Section } from "@/components/tracklet/page";
import { Switch } from "@/components/ui/switch";
import { useWorkspace } from "@/features/workspace/context";
import { done, useAdminAction } from "../admin-api";
import type { Words } from "./github-app-status";

type Team = { id: string; name: string; key: string; resources: string[] | null };

export function TeamResources({
  provider,
  words,
  known,
  labels = {},
  defaultAll = true,
  audience = false,
  teams,
}: {
  provider: string;
  words: Words;
  /** Every resource read or chosen, to choose among. */
  known: string[];
  /** Names to show for resources whose id is not one. */
  labels?: Record<string, string>;
  /** A team that chose nothing takes all of them (else none). */
  defaultAll?: boolean;
  /** Everyone in a chosen resource reads what is sent there (Slack's channels). */
  audience?: boolean;
  teams: Team[];
}) {
  const rule = defaultAll
    ? `A team takes all of them unless you choose.`
    : `A team takes none unless you choose.`;
  const who = audience
    ? ` Everyone in a chosen ${words.one} reads the titles of that team's issues.`
    : "";
  return (
    <Section title="Teams" description={`Which ${words.many} each team takes. ${rule}${who}`}>
      <List empty="No teams">
        {teams.map((team) => (
          <TeamRow
            key={team.id}
            provider={provider}
            words={words}
            known={known}
            labels={labels}
            defaultAll={defaultAll}
            team={team}
          />
        ))}
      </List>
    </Section>
  );
}

function TeamRow({
  provider,
  words,
  known,
  labels,
  defaultAll,
  team,
}: {
  provider: string;
  words: Words;
  known: string[];
  labels: Record<string, string>;
  defaultAll: boolean;
  team: Team;
}) {
  const { id: ws } = useWorkspace();
  const choose = useAdminAction(ws, (resources: string[] | null) =>
    done(
      "PUT",
      `/workspaces/${ws}/integrations/${encodeURIComponent(provider)}/teams/${team.id}/resources`,
      { resources },
    ),
  );
  // Where a team takes none until it chooses, there is no "all" to switch to.
  const all = defaultAll && team.resources === null;
  const chosen = new Set((team.resources ?? []).map((r) => r.toLowerCase()));
  const toggle = (resource: string, on: boolean) => {
    const kept = (team.resources ?? []).filter((r) => r.toLowerCase() !== resource.toLowerCase());
    choose.mutate(on ? [...kept, resource] : kept);
  };
  return (
    <Row>
      <span className="mr-auto font-medium text-fg">{team.name}</span>
      <span className="text-xs text-fg-tertiary">
        {all ? `All ${words.many}` : chosen.size === 0 ? "None" : `${chosen.size} chosen`}
      </span>
      {defaultAll && (
        <Switch
          aria-label={`All ${words.many} for ${team.name}`}
          checked={all}
          onCheckedChange={(on) => choose.mutate(on ? null : [])}
        />
      )}
      {!all && (
        <fieldset
          aria-label={`${team.name} ${words.many}`}
          className="flex w-full flex-wrap gap-x-4 gap-y-1 pb-1"
        >
          {known.length === 0 && (
            <p className="text-xs text-fg-tertiary">Nothing read yet: connect an account first.</p>
          )}
          {known.map((resource) => (
            <label
              key={resource}
              className="flex items-center gap-1.5 font-mono text-xs text-fg-secondary"
            >
              <input
                type="checkbox"
                checked={chosen.has(resource.toLowerCase())}
                onChange={(e) => toggle(resource, e.target.checked)}
              />
              {labels[resource] ? `#${labels[resource]}` : resource}
            </label>
          ))}
        </fieldset>
      )}
    </Row>
  );
}
