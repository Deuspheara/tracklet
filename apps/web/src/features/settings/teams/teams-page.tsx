import { useMutation, useQueryClient } from "@tanstack/react-query";
import { Link, useNavigate } from "@tanstack/react-router";
import { ChevronRight } from "lucide-react";
import { useState } from "react";
import { createTeamMutation } from "@/api/generated/@tanstack/react-query.gen";
import { TextInput } from "@/components/tracklet/form";
import { TeamMark } from "@/components/tracklet/logo";
import { List, Section } from "@/components/tracklet/page";
import { Button } from "@/components/ui/button";
import { useWorkspace } from "@/features/workspace/context";
import { invalidate } from "@/features/workspace/live";
import { teamColor } from "@/features/workspace/lookups";
import { t } from "@/i18n";
import { ADMIN } from "@/lib/roles";
import { SettingsPage } from "../settings-page";
import { suggestKey } from "./team-key";

export function TeamsPage() {
  const { slug, directory } = useWorkspace();
  return (
    <SettingsPage title={t("nav.teams")} description={t("admin.teams.description")}>
      {directory.me.role >= ADMIN && <NewTeam />}
      <Section title={t("admin.teams.all")}>
        <List empty={t("admin.teams.empty")}>
          {directory.teams.map((team) => (
            <li key={team.id}>
              <Link
                to="/$slug/settings/teams/$key"
                params={{ slug, key: team.key }}
                className="flex min-h-12 items-center gap-3 px-4 py-2 hover:bg-row-hover"
              >
                <TeamMark name={team.name} color={teamColor(team)} />
                <span className="font-medium text-fg">{team.name}</span>
                <span className="font-mono text-xs text-fg-meta">{team.key}</span>
                <span className="ml-auto text-xs text-fg-tertiary">
                  {t("admin.teams.members", { count: team.member_ids.length })}
                </span>
                <ChevronRight size={14} className="text-fg-quaternary" />
              </Link>
            </li>
          ))}
        </List>
      </Section>
    </SettingsPage>
  );
}

function NewTeam() {
  const { id: ws, slug } = useWorkspace();
  const client = useQueryClient();
  const navigate = useNavigate();
  const [name, setName] = useState("");
  const [key, setKey] = useState<string | null>(null);
  const create = useMutation(createTeamMutation());
  const chosen = key ?? suggestKey(name);

  return (
    <form
      className="flex flex-wrap items-center gap-2"
      onSubmit={(e) => {
        e.preventDefault();
        create.mutate(
          { path: { ws }, body: { name, key: chosen } },
          {
            onSuccess: async (team) => {
              await invalidate(client, ws, new Set(["getDirectory"]));
              void navigate({ to: "/$slug/settings/teams/$key", params: { slug, key: team.key } });
            },
          },
        );
      }}
    >
      <TextInput
        aria-label={t("admin.teams.new.name")}
        maxLength={120}
        placeholder={t("admin.teams.new.placeholder")}
        className="flex-1"
        value={name}
        onChange={(e) => setName(e.target.value)}
      />
      <TextInput
        aria-label={t("admin.teams.new.key")}
        placeholder={t("admin.teams.new.keyPlaceholder")}
        className="w-24 font-mono uppercase"
        maxLength={6}
        value={chosen}
        onChange={(e) => setKey(e.target.value.toUpperCase())}
      />
      <Button type="submit" disabled={!name.trim() || chosen.length < 2 || create.isPending}>
        {t("admin.teams.create")}
      </Button>
    </form>
  );
}
