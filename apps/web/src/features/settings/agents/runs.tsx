/** Asking the agent for something, and what each run said and came to. */

import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { errorMessage, refusal } from "@/api/errors";
import { List, Row, Section } from "@/components/tracklet/page";
import { Button } from "@/components/ui/button";
import { Textarea } from "@/components/ui/textarea";
import { SessionRecap } from "@/features/agent/session-recap";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { ago } from "@/lib/dates";
import { adminQueries, done, useAdminAction } from "../admin-api";
import { credits } from "./limits";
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
      title={t("agentSettings.runs.ask")}
      description={`${t("agentSettings.runs.description")} ${bounds}`.trim()}
    >
      {unavailable ? (
        <p className="text-fg-tertiary">
          {t("agentSettings.runs.off", { why: refusal(unavailable) })}
        </p>
      ) : (
        <form
          className="flex flex-col items-start gap-2"
          onSubmit={(event) => {
            event.preventDefault();
            if (prompt.trim()) start.mutate(prompt, { onSuccess: () => setPrompt("") });
          }}
        >
          <Textarea
            aria-label={t("agentSettings.runs.prompt")}
            placeholder={t("agentSettings.runs.placeholder")}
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
            {t("agentSettings.runs.start")}
          </Button>
        </form>
      )}
      {runs.length > 0 && (
        <List empty={t("agentSettings.runs.none")}>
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
          {!!run.cost_credits && ` · ${credits(run.cost_credits)}`}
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
        {t("agentSettings.runs.details")}
      </Button>
      {going(run) && (
        <Button
          size="sm"
          variant="outline"
          disabled={cancel.isPending}
          onClick={() => cancel.mutate(undefined)}
        >
          {t("agentSettings.runs.stop")}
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
      {!going(query.data) && <SessionRecap recap={query.data.recap} />}
      <ol className="flex flex-col gap-1">
        {said.map((line, at) => (
          // biome-ignore lint/suspicious/noArrayIndexKey: lines are only ever added at the end
          <li key={at} className="whitespace-pre-wrap break-words text-fg-secondary">
            <span className="text-fg-meta">
              {line.role === "user" ? t("agentSettings.runs.you") : t("agentSettings.runs.agent")}
            </span>
            {line.text}
          </li>
        ))}
      </ol>
    </div>
  );
}
