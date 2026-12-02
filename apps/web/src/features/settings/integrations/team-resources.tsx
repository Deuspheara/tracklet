/** Which of a connector's resources each team takes: all of them (the default) or a chosen few. */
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
  teams,
}: {
  provider: string;
  words: Words;
  /** Every resource read or chosen, to choose among. */
  known: string[];
  teams: Team[];
}) {
  return (
    <Section
      title="Teams"
      description={`Which ${words.many} each team takes. A team takes all of them unless you choose.`}
    >
      <List empty="No teams">
        {teams.map((team) => (
          <TeamRow key={team.id} provider={provider} words={words} known={known} team={team} />
        ))}
      </List>
    </Section>
  );
}

function TeamRow({
  provider,
  words,
  known,
  team,
}: {
  provider: string;
  words: Words;
  known: string[];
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
  const all = team.resources === null;
  const chosen = new Set((team.resources ?? []).map((r) => r.toLowerCase()));
  const toggle = (resource: string, on: boolean) => {
    const kept = (team.resources ?? []).filter((r) => r.toLowerCase() !== resource.toLowerCase());
    choose.mutate(on ? [...kept, resource] : kept);
  };
  return (
    <Row>
      <span className="mr-auto font-medium text-fg">{team.name}</span>
      <span className="text-xs text-fg-tertiary">
        {all ? `All ${words.many}` : `${chosen.size} chosen`}
      </span>
      <Switch
        aria-label={`All ${words.many} for ${team.name}`}
        checked={all}
        onCheckedChange={(on) => choose.mutate(on ? null : [])}
      />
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
              {resource}
            </label>
          ))}
        </fieldset>
      )}
    </Row>
  );
}
