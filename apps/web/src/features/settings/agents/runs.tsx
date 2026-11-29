/** Asking the agent for something, and what each run said and came to. */
import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { errorMessage } from "@/api/errors";
import { List, Row, Section } from "@/components/tracklet/page";
import { Button } from "@/components/ui/button";
import { Textarea } from "@/components/ui/textarea";
import { useWorkspace } from "@/features/workspace/context";
import { ago } from "@/lib/dates";
import { adminQueries, done, useAdminAction } from "../admin-api";
import { cost } from "./limits";
import { going, type Run, runWord, sentence, usage } from "./words";

export function Runs({
  runs,
  unavailable,
  bounds,
}: {
  runs: Run[];
  unavailable: string | null;
  /** What stops a run, in a sentence. */
  bounds: string;
}) {
  const { id: ws } = useWorkspace();
  const [prompt, setPrompt] = useState("");
  const start = useAdminAction(ws, (text: string) =>
    done("POST", `/workspaces/${ws}/ai/runs`, { prompt: text }),
  );
  return (
    <Section
      title="Ask the agent"
      description={`It acts with your rights. It waits for you where approval is needed. ${bounds}`.trim()}
    >
      {unavailable ? (
        <p className="text-fg-tertiary">Agent runs are off: {unavailable}.</p>
      ) : (
        <form
          className="flex flex-col items-start gap-2"
          onSubmit={(event) => {
            event.preventDefault();
            if (prompt.trim()) start.mutate(prompt, { onSuccess: () => setPrompt("") });
          }}
        >
          <Textarea
            aria-label="What the agent should do"
            placeholder="Link pull request owner/repository#12 to ENG-4"
            maxLength={8000}
            value={prompt}
            onChange={(event) => setPrompt(event.target.value)}
          />
          {start.error && (
            <p role="alert" className="text-xs text-danger">
              {errorMessage(start.error)}
            </p>
          )}
          <Button type="submit" disabled={start.isPending || !prompt.trim()}>
            Start
          </Button>
        </form>
      )}
      {runs.length > 0 && (
        <List empty="No runs">
          {runs.map((run) => (
            <RunRow key={run.id} run={run} />
          ))}
        </List>
      )}
    </Section>
  );
}

export function RunRow({ run }: { run: Run }) {
  const { id: ws } = useWorkspace();
  const [open, setOpen] = useState(false);
  const cancel = useAdminAction(ws, () =>
    done("POST", `/workspaces/${ws}/ai/runs/${run.id}/cancel`),
  );
  return (
    <Row>
      <div className="mr-auto min-w-0">
        <p className="truncate font-medium text-fg" title={run.prompt}>
          {run.prompt}
        </p>
        <p className="text-xs text-fg-tertiary">
          {runWord(run)} · {ago(run.created_at)}
          {run.cost_micro_usd > 0 && ` · ${cost(run.cost_micro_usd)}`}
        </p>
        {run.summary && <p className="whitespace-pre-wrap text-fg-secondary">{run.summary}</p>}
        {run.problem && <p className="text-xs text-danger">{sentence(run.problem)}</p>}
        {cancel.error && (
          <p role="alert" className="text-xs text-danger">
            {errorMessage(cancel.error)}
          </p>
        )}
      </div>
      <Button size="sm" variant="ghost" aria-expanded={open} onClick={() => setOpen(!open)}>
        Details
      </Button>
      {going(run) && (
        <Button
          size="sm"
          variant="outline"
          disabled={cancel.isPending}
          onClick={() => cancel.mutate(undefined)}
        >
          Stop
        </Button>
      )}
      {open && <RunDetail id={run.id} />}
    </Row>
  );
}

function RunDetail({ id }: { id: string }) {
  const { id: ws } = useWorkspace();
  const query = useQuery(adminQueries.agentRun(ws, id));
  if (query.error) {
    return (
      <p role="alert" className="w-full text-xs text-danger">
        {errorMessage(query.error)}
      </p>
    );
  }
  if (!query.data) return null;
  const { said } = query.data;
  return (
    <div className="flex w-full flex-col gap-1 border-t border-subtle pt-2 text-xs">
      <p className="text-fg-meta">{usage(query.data)}</p>
      <ol className="flex flex-col gap-1">
        {said.map((line, at) => (
          // biome-ignore lint/suspicious/noArrayIndexKey: lines are only ever added at the end
          <li key={at} className="whitespace-pre-wrap break-words text-fg-secondary">
            <span className="text-fg-meta">{line.role === "user" ? "You" : "Agent"}: </span>
            {line.text}
          </li>
        ))}
      </ol>
    </div>
  );
}
