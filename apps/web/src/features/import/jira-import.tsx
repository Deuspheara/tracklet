/** Bringing a Jira project in (ADR 0031): admins start a run with an API token or Jira's CSV
 * export, then follow it here. The token goes to the server for that run only and is not kept. */
import { queryOptions, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { z } from "zod";
import { core } from "@/api/core";
import { errorMessage } from "@/api/errors";
import { Field, TextInput } from "@/components/tracklet/form";
import { List, Row, Section } from "@/components/tracklet/page";
import { Button } from "@/components/ui/button";
import { useWorkspace } from "@/features/workspace/context";
import { ago } from "@/lib/dates";

const run = z.object({
  id: z.string(),
  source: z.string(),
  project: z.string(),
  state: z.enum(["running", "done", "failed"]),
  issues: z.number(),
  report: z.array(z.string()),
  created_at: z.number(),
  finished_at: z.number().nullable(),
});
export type ImportRun = z.infer<typeof run>;

/** The server reads no more. */
const MOST_BYTES = 20 * 1024 * 1024;

export const importRuns = (ws: string) =>
  queryOptions({
    queryKey: ["admin", ws, "imports"],
    queryFn: () => core("GET", `/workspaces/${ws}/imports`, z.object({ runs: z.array(run) })),
    // Followed while one runs.
    refetchInterval: (q) => (q.state.data?.runs.some((r) => r.state === "running") ? 2000 : false),
  });

export function JiraImport() {
  const { id: ws } = useWorkspace();
  const client = useQueryClient();
  const runs = useQuery(importRuns(ws));
  const [project, setProject] = useState("");
  const [site, setSite] = useState("");
  const [email, setEmail] = useState("");
  const [token, setToken] = useState("");
  const [refused, setRefused] = useState("");
  const start = useMutation({
    mutationFn: (body: object) =>
      core("POST", `/workspaces/${ws}/imports/jira`, z.object({ id: z.string() }), body),
    onSuccess: () => setToken(""),
    onSettled: () => client.invalidateQueries({ queryKey: ["admin", ws, "imports"] }),
  });
  const running = runs.data?.runs.some((r) => r.state === "running") ?? false;
  const fromFile = async (file: File | undefined) => {
    setRefused("");
    if (!file) return;
    if (file.size > MOST_BYTES) {
      setRefused("The file is larger than 20 MB.");
      return;
    }
    start.mutate({ project, csv: await file.text() });
  };

  return (
    <Section
      title="From Jira"
      description="A Jira project becomes a team with its statuses, labels, issues and comments. People come in as members without accounts unless their email matches a member. Importing again adds only what is new."
    >
      <div className="flex flex-col gap-3">
        <Field label="Project key" hint="The key in front of its issues, such as ENG.">
          {(id) => (
            <TextInput
              id={id}
              className="w-40"
              value={project}
              onChange={(e) => setProject(e.target.value.toUpperCase())}
            />
          )}
        </Field>
        <Field
          label="Jira site"
          hint="Jira Cloud or Data Center, such as https://acme.atlassian.net"
        >
          {(id) => (
            <TextInput
              id={id}
              type="url"
              className="w-96"
              value={site}
              onChange={(e) => setSite(e.target.value)}
            />
          )}
        </Field>
        <Field label="Email" hint="Jira Cloud only. Leave empty for a Data Center access token.">
          {(id) => (
            <TextInput
              id={id}
              type="email"
              className="w-96"
              value={email}
              onChange={(e) => setEmail(e.target.value)}
            />
          )}
        </Field>
        <Field label="API token" hint="Used for this import only, never kept.">
          {(id) => (
            <TextInput
              id={id}
              type="password"
              autoComplete="off"
              className="w-96"
              value={token}
              onChange={(e) => setToken(e.target.value)}
            />
          )}
        </Field>
        <div className="flex flex-wrap items-center gap-3">
          <Button
            disabled={!project || !site || !token || running || start.isPending}
            onClick={() => start.mutate({ project, site, email: email || undefined, token })}
          >
            Import from Jira
          </Button>
          <span className="text-fg-tertiary">or</span>
          <Field label="Jira's CSV export (all fields)">
            {(id) => (
              <input
                id={id}
                type="file"
                accept=".csv,text/csv"
                disabled={!project || running || start.isPending}
                className="text-fg-secondary"
                onChange={(e) => void fromFile(e.target.files?.[0])}
              />
            )}
          </Field>
        </div>
        {(refused || start.error) && (
          <p role="alert" className="text-danger">
            {refused || errorMessage(start.error)}
          </p>
        )}
        {(runs.data?.runs.length ?? 0) > 0 && (
          <List empty="No imports yet">
            {(runs.data?.runs ?? []).map((r) => (
              <RunRow key={r.id} run={r} />
            ))}
          </List>
        )}
      </div>
    </Section>
  );
}

const WORDS: Record<ImportRun["state"], string> = {
  running: "Importing…",
  done: "Imported",
  failed: "Failed",
};

function RunRow({ run }: { run: ImportRun }) {
  return (
    <Row>
      <span className="font-medium text-fg">{run.project}</span>
      <span className="text-fg-tertiary">
        {run.source === "jira" ? "API" : "CSV"} · {ago(run.created_at)}
      </span>
      <span
        role={run.state === "running" ? "status" : undefined}
        className={run.state === "failed" ? "ml-auto text-danger" : "ml-auto text-fg-secondary"}
      >
        {WORDS[run.state]}
        {run.issues > 0 && ` · ${run.issues} issues`}
      </span>
      {run.state !== "running" && run.report.length > 0 && (
        <ul className="w-full pb-1 font-mono text-xs text-fg-tertiary">
          {run.report.map((line, i) => (
            // Lines may repeat; their order tells them apart.
            // biome-ignore lint/suspicious/noArrayIndexKey: see above
            <li key={i}>{line}</li>
          ))}
        </ul>
      )}
    </Row>
  );
}
