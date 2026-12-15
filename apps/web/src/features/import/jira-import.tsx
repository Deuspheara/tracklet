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
import { t } from "@/i18n";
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
      setRefused(t("import.jira.tooLarge"));
      return;
    }
    start.mutate({ project, csv: await file.text() });
  };

  return (
    <Section title={t("import.jira.title")} description={t("import.jira.description")}>
      <div className="flex flex-col gap-3">
        <Field label={t("import.jira.key")} hint={t("import.jira.keyHint")}>
          {(id) => (
            <TextInput
              id={id}
              className="w-40"
              value={project}
              onChange={(e) => setProject(e.target.value.toUpperCase())}
            />
          )}
        </Field>
        <Field label={t("import.jira.site")} hint={t("import.jira.siteHint")}>
          {(id) => (
            <TextInput
              id={id}
              type="url"
              className="w-96 max-w-full"
              value={site}
              onChange={(e) => setSite(e.target.value)}
            />
          )}
        </Field>
        <Field label={t("import.jira.email")} hint={t("import.jira.emailHint")}>
          {(id) => (
            <TextInput
              id={id}
              type="email"
              className="w-96 max-w-full"
              value={email}
              onChange={(e) => setEmail(e.target.value)}
            />
          )}
        </Field>
        <Field label={t("import.jira.token")} hint={t("import.jira.tokenHint")}>
          {(id) => (
            <TextInput
              id={id}
              type="password"
              autoComplete="off"
              className="w-96 max-w-full"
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
            {t("import.jira.start")}
          </Button>
          <span className="text-fg-tertiary">{t("import.jira.or")}</span>
          <Field label={t("import.jira.csv")}>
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
          <List empty={t("import.jira.none")}>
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
  running: t("import.jira.running"),
  done: t("import.jira.done"),
  failed: t("import.jira.failed"),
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
        {run.issues > 0 && ` · ${t("import.jira.issues", { count: run.issues })}`}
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
