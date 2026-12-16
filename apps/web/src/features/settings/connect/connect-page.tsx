/**
 * Connect a coding tool over MCP: choose who it acts as (a new agent gets a name of its own),
 * make a key, paste the setup. The key lives only in this component, so leaving the page
 * forgets it. Admins also rename the workspace's agents here.
 */

import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { z } from "zod";
import { core } from "@/api/core";
import { CopyBlock, Field, Select, TextInput } from "@/components/tracklet/form";
import { List, Section, Setting } from "@/components/tracklet/page";
import { Button, buttonVariants } from "@/components/ui/button";
import { Switch } from "@/components/ui/switch";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { ADMIN } from "@/lib/roles";
import { adminQueries, newToken, useAdminAction } from "../admin-api";
import { SettingsPage } from "../settings-page";
import { AGENT_NAME_MAX, freeName, nameProblem } from "./agent-name";
import { AgentNames } from "./agent-names";
import {
  endpoint,
  installLink,
  KEY_PLACEHOLDER,
  keyName,
  snippet,
  TOOLS,
  type Tool,
} from "./setup";

type ActsAs = "agent" | "me";

const newAgent = z.object({ token: z.string(), name: z.string().optional() });

export function ConnectPage() {
  const { id: ws, directory } = useWorkspace();
  const admin = directory.me.role >= ADMIN;
  const [actsAs, setActsAs] = useState<ActsAs>(admin ? "agent" : "me");
  const [readOnly, setReadOnly] = useState(false);
  const [tool, setTool] = useState<Tool>("claude");
  const [key, setKey] = useState<string | null>(null);
  // What the person typed; until then, a free name for the tool chosen.
  const [typed, setTyped] = useState<string | null>(null);
  // Names given on this visit, before the directory or the key list shows them.
  const [given, setGiven] = useState<string[]>([]);
  const keys = useQuery({ ...adminQueries.tokens(ws), enabled: admin });
  const taken = [
    ...directory.users.map((u) => u.name),
    ...(keys.data?.tokens ?? []).map((t) => t.name),
    ...given,
  ];
  const name = typed ?? freeName(keyName(tool), taken);
  const problem = actsAs === "agent" ? nameProblem(name) : null;

  const make = useAdminAction(ws, async () => {
    const scopes = readOnly ? "read" : "read write comment";
    if (actsAs === "agent") {
      const made = await core("POST", `/workspaces/${ws}/agents`, newAgent, {
        name: name.trim(),
        scopes,
        // An agent reads the teams it belongs to: those of the person adding it, at most.
        team_ids: directory.teams
          .filter((t) => t.member_ids.includes(directory.me.user_id))
          .map((t) => t.id),
      });
      setGiven((g) => [...g, made.name ?? name.trim()]);
      setTyped(null);
      setKey(made.token);
    } else {
      const made = await core("POST", `/workspaces/${ws}/tokens`, newToken, {
        name: keyName(tool),
        scopes,
      });
      setKey(made.token);
    }
  });

  const url = endpoint(window.location.origin, readOnly);
  const setup = snippet(tool, url, key ?? KEY_PLACEHOLDER);
  const link = key ? installLink(tool, url, key) : null;
  // The screen shows the key masked; copying gives the real one.
  const shown = key ? snippet(tool, url, `${key.slice(0, 8)}…`).text : setup.text;

  return (
    <SettingsPage
      crumbs={[t("settings.connections")]}
      title={t("settings.connect")}
      description={t("connect.description")}
    >
      <Section title={t("connect.step.key")}>
        <List empty="">
          {[
            <Setting
              key="who"
              title={t("connect.actsAs")}
              description={actsAs === "agent" ? t("connect.actsAs.agent") : t("connect.actsAs.me")}
            >
              <Select
                aria-label={t("connect.actsAs")}
                value={actsAs}
                onChange={(e) => {
                  setActsAs(e.target.value as ActsAs);
                  setKey(null);
                }}
              >
                {admin && <option value="agent">{t("connect.newAgent")}</option>}
                <option value="me">{t("connect.me")}</option>
              </Select>
            </Setting>,
            ...(actsAs === "agent"
              ? [
                  <Setting
                    key="name"
                    title={t("common.name")}
                    description={problem ?? t("connect.name.description")}
                  >
                    <TextInput
                      aria-label={t("connect.agentName")}
                      aria-invalid={!!problem}
                      className="w-56"
                      maxLength={AGENT_NAME_MAX + 20}
                      value={name}
                      onChange={(e) => setTyped(e.target.value)}
                    />
                  </Setting>,
                ]
              : []),
            <Setting
              key="ro"
              title={t("connect.readOnly")}
              description={t("connect.readOnly.description")}
            >
              <Switch
                aria-label={t("connect.readOnly")}
                checked={readOnly}
                onCheckedChange={(next) => {
                  setReadOnly(next);
                  setKey(null);
                }}
              />
            </Setting>,
            <Setting
              key="make"
              title={key ? t("connect.keyCreated") : t("connect.key")}
              description={key ? t("connect.copyNow") : t("connect.onDemand")}
            >
              <Button disabled={make.isPending || !!problem} onClick={() => make.mutate(undefined)}>
                {make.isPending
                  ? t("connect.creating")
                  : key
                    ? t("connect.createAnother")
                    : t("connect.createKey")}
              </Button>
            </Setting>,
          ]}
        </List>
      </Section>
      <Section title={t("connect.step.tool")}>
        <Field label={t("connect.tool")}>
          {(id) => (
            <Select
              id={id}
              className="w-56"
              value={tool}
              onChange={(e) => setTool(e.target.value as Tool)}
            >
              {TOOLS.map((t) => (
                <option key={t.id} value={t.id}>
                  {t.label}
                </option>
              ))}
            </Select>
          )}
        </Field>
        <p className="text-fg-secondary">{setup.intro}</p>
        <CopyBlock label={t("connect.setup")} value={setup.text} shown={shown} />
        {setup.note && <p className="text-xs text-fg-tertiary">{setup.note}</p>}
        {link && (
          <div>
            <a href={link} className={buttonVariants({ variant: "outline" })}>
              {t("connect.addTo", { tool: TOOLS.find((x) => x.id === tool)?.label ?? "" })}
            </a>
          </div>
        )}
      </Section>
      {admin && <AgentNames ws={ws} agents={directory.users.filter((u) => u.is_agent)} />}
    </SettingsPage>
  );
}
