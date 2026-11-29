/** The admin's rules: whether agents act, who reaches pull requests, and the limits. */
import { useState } from "react";
import { z } from "zod";
import { core } from "@/api/core";
import { errorMessage } from "@/api/errors";
import { EditableText, Select } from "@/components/tracklet/form";
import { List, Section, Setting } from "@/components/tracklet/page";
import { Button } from "@/components/ui/button";
import { Switch } from "@/components/ui/switch";
import { useWorkspace } from "@/features/workspace/context";
import { type agents, pullAccess, useAdminAction } from "../admin-api";
import { explain, type Group, LIMITS, type Limit, read, typed } from "./limits";

type Settings = z.infer<typeof agents>["settings"];

const saved = z.object({ saved: z.boolean() });

/** What a save changes; the rest stays. */
interface Change {
  enabled?: boolean;
  confirm_writes?: boolean;
  pull_request_access?: z.infer<typeof pullAccess>;
  link_without_approval?: boolean;
  limits?: Record<string, number | null>;
}

function useSave(settings: Settings) {
  const { id: ws } = useWorkspace();
  const { enabled, confirm_writes } = settings;
  return useAdminAction(ws, (change: Change) =>
    core("PUT", `/workspaces/${ws}/ai/settings`, saved, { enabled, confirm_writes, ...change }),
  );
}

function Problem({ of }: { of: string | null }) {
  return of ? (
    <p role="alert" className="text-xs text-danger">
      {of}
    </p>
  ) : null;
}

export function Rules({ settings }: { settings: Settings }) {
  const save = useSave(settings);
  return (
    <>
      <Section title="Rules" description="What agents may do in this workspace.">
        <Problem of={save.error ? errorMessage(save.error) : null} />
        <List empty="">
          {[
            <Setting key="on" title="Agents may act" description="Off: every action is refused.">
              <Switch
                aria-label="Agents may act"
                checked={settings.enabled}
                onCheckedChange={(enabled) => save.mutate({ enabled })}
              />
            </Setting>,
            <Setting
              key="confirm"
              title="Approve every change"
              description="Even a single one waits for a person."
            >
              <Switch
                aria-label="Approve every change"
                checked={settings.confirm_writes}
                onCheckedChange={(confirm_writes) => save.mutate({ confirm_writes })}
              />
            </Setting>,
            ...(settings.link_without_approval === undefined
              ? []
              : [
                  <Setting
                    key="unasked"
                    title="Link pull requests without approval"
                    description={
                      settings.confirm_writes
                        ? "Has no effect while every change is approved."
                        : "Links, and the comment posted with them, go ahead until the hourly limit. A comment cannot be undone."
                    }
                  >
                    <Switch
                      aria-label="Link pull requests without approval"
                      checked={settings.link_without_approval}
                      disabled={settings.confirm_writes}
                      onCheckedChange={(link_without_approval) =>
                        save.mutate({ link_without_approval })
                      }
                    />
                  </Setting>,
                ]),
            <Setting
              key="pulls"
              title="Pull requests through agents"
              description="Who may have an agent read, link or comment on a pull request of a connected repository. Admins always may, guests never."
            >
              <Select
                aria-label="Pull requests through agents"
                value={settings.pull_request_access}
                onChange={(e) =>
                  save.mutate({ pull_request_access: pullAccess.parse(e.target.value) })
                }
              >
                <option value="github_teams">Teams that use GitHub</option>
                <option value="members">Every member</option>
                <option value="admins">Admins only</option>
              </Select>
            </Setting>,
          ]}
        </List>
      </Section>
      <Limits
        settings={settings}
        group="run"
        title="Run limits"
        description="A run that reaches one stops and says which."
      />
      <Limits
        settings={settings}
        group="approval"
        title="Without approval"
        description={
          settings.link_without_approval
            ? "Past these, a person is asked. Apart from pull request links, what leaves Tracklet is always asked."
            : "Past these, a person is asked. What leaves Tracklet is always asked."
        }
      />
    </>
  );
}

function Limits({
  settings,
  group,
  title,
  description,
}: {
  settings: Settings;
  group: Group;
  title: string;
  description: string;
}) {
  const save = useSave(settings);
  /** What was typed and cannot be saved. */
  const [wrong, setWrong] = useState<string | null>(null);
  const rows = LIMITS.filter((kind) => kind.group === group).flatMap((kind) => {
    const limit = settings.limits.find((l: Limit) => l.key === kind.key);
    if (!limit) return [];
    const set = (value: number | null) => save.mutate({ limits: { [kind.key]: value } });
    return [
      <Setting key={kind.key} title={kind.title} description={explain(kind, limit)}>
        <div className="flex items-center gap-2">
          {limit.own !== null && (
            <Button
              variant="ghost"
              size="sm"
              aria-label={`${kind.title}: back to the default`}
              onClick={() => {
                setWrong(null);
                set(null);
              }}
            >
              Reset
            </Button>
          )}
          <EditableText
            aria-label={kind.title}
            inputMode={kind.money ? "decimal" : "numeric"}
            className="w-28 text-right tabular-nums"
            required={false}
            value={typed(kind, limit.value)}
            onSave={(text) => {
              // Emptied: the default again.
              const next = text ? read(kind, limit, text) : { value: null };
              if ("wrong" in next) return setWrong(next.wrong);
              setWrong(null);
              set(next.value);
            }}
          />
        </div>
      </Setting>,
    ];
  });
  if (!rows.length) return null;
  return (
    <Section title={title} description={description}>
      <Problem of={wrong ?? (save.error ? errorMessage(save.error) : null)} />
      <List empty="">{rows}</List>
    </Section>
  );
}
