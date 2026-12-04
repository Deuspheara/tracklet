/**
 * Renaming the workspace's agents (TRK-201). The server changes the agent's account and its
 * synced user, so past comments, history and pickers show the new name on every client.
 */
import { useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { z } from "zod";
import { core } from "@/api/core";
import type { Person } from "@/api/generated";
import { Avatar } from "@/components/tracklet/avatar";
import { TextInput } from "@/components/tracklet/form";
import { List, Row, Section } from "@/components/tracklet/page";
import { Button } from "@/components/ui/button";
import { invalidate } from "@/features/workspace/live";
import { useAdminAction } from "../admin-api";
import { AGENT_NAME_MAX, nameProblem } from "./agent-name";

const renamed = z.object({ agent_id: z.string(), name: z.string() });

export function AgentNames({ ws, agents }: { ws: string; agents: Person[] }) {
  // Agents removed from the workspace keep their name on what they wrote, but are not listed.
  const current = agents.filter((a) => a.role != null);
  return (
    <Section
      title="Agents"
      description="Each connected tool can act as an agent of its own. Its name shows on everything it writes."
    >
      <List empty="No agents yet: create a key for a new agent above.">
        {current.map((a) => (
          <AgentRow key={a.id} ws={ws} agent={a} />
        ))}
      </List>
    </Section>
  );
}

function AgentRow({ ws, agent }: { ws: string; agent: Person }) {
  const client = useQueryClient();
  const [draft, setDraft] = useState<string | null>(null);
  const rename = useAdminAction(ws, async (name: string) => {
    const done = await core("PATCH", `/workspaces/${ws}/agents/${agent.id}`, renamed, { name });
    await invalidate(client, ws, new Set(["getDirectory"]));
    return done;
  });
  const problem = draft === null ? null : nameProblem(draft);
  const save = () => {
    if (draft === null || problem) return;
    const name = draft.trim();
    if (name === agent.name) return setDraft(null);
    rename.mutate(name, { onSuccess: () => setDraft(null) });
  };

  return (
    <Row>
      <Avatar name={agent.name} agent size={28} />
      {draft === null ? (
        <>
          <p className="mr-auto min-w-0 truncate font-medium text-fg">{agent.name}</p>
          <Button variant="ghost" size="sm" onClick={() => setDraft(agent.name)}>
            Rename
          </Button>
        </>
      ) : (
        <form
          className="mr-auto flex min-w-0 flex-1 flex-wrap items-center gap-2"
          onSubmit={(e) => {
            e.preventDefault();
            save();
          }}
        >
          <TextInput
            aria-label={`New name for ${agent.name}`}
            aria-invalid={!!problem}
            aria-describedby={problem ? `${agent.id}-problem` : undefined}
            className="w-56"
            maxLength={AGENT_NAME_MAX + 20}
            autoFocus
            value={draft}
            onChange={(e) => setDraft(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Escape") setDraft(null);
            }}
          />
          <Button type="submit" size="sm" disabled={!!problem || rename.isPending}>
            {rename.isPending ? "Saving..." : "Save"}
          </Button>
          <Button type="button" variant="ghost" size="sm" onClick={() => setDraft(null)}>
            Cancel
          </Button>
          {problem && (
            <p id={`${agent.id}-problem`} className="w-full text-xs text-fg-secondary">
              {problem}
            </p>
          )}
        </form>
      )}
    </Row>
  );
}
