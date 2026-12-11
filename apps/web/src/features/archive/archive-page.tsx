/** What a team has deleted or archived, each with a way back. */

import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import type { ReactNode } from "react";
import { errorMessage } from "@/api/errors";
import { getArchiveOptions, restoreIssueMutation } from "@/api/generated/@tanstack/react-query.gen";
import { remove, unarchive, useRecords, useWrite } from "@/api/records";
import { EmptyState } from "@/components/tracklet/empty-state";
import { Button } from "@/components/ui/button";
import { PageHeader } from "@/features/shell/page-header";
import { useWorkspace } from "@/features/workspace/context";
import { invalidate } from "@/features/workspace/live";
import { t } from "@/i18n";
import { formatDate } from "@/lib/dates";

const DAY_MS = 86_400_000;

export function ArchivePage({ teamKey }: { teamKey: string }) {
  const { lookups } = useWorkspace();
  const team = lookups.teamsByKey.get(teamKey.toUpperCase());
  if (!team) {
    return (
      <>
        <PageHeader crumbs={[teamKey]} />
        <EmptyState title={t("team.notFound")} />
      </>
    );
  }
  return <Contents key={team.id} teamId={team.id} name={team.name} />;
}

function Contents({ teamId, name }: { teamId: string; name: string }) {
  const { id: ws, slug } = useWorkspace();
  const client = useQueryClient();
  const query = useQuery(getArchiveOptions({ path: { ws, team: teamId } }));
  const reread = () => invalidate(client, ws, new Set(["getArchive", "listIssues", "getIssue"]));
  const restore = useMutation({ ...restoreIssueMutation(), onSettled: reread });
  const { send } = useWrite();
  const cycleMarks = useRecords("cycle_archive", { field: "team_id", value: teamId });
  const data = query.data;
  const empty =
    data &&
    data.deleted.length + data.issues.length + data.projects.length + data.cycles.length === 0;

  const issue = (identifier: string, title: string) => (
    <Link
      to="/$slug/issue/$identifier"
      params={{ slug, identifier }}
      className="flex min-w-0 flex-1 items-center gap-3"
    >
      <span className="w-16 shrink-0 font-mono text-xs text-fg-meta">{identifier}</span>
      <span className="truncate font-medium text-fg">{title}</span>
    </Link>
  );
  const named = (label: string) => (
    <span className="min-w-0 flex-1 truncate font-medium text-fg">{label}</span>
  );

  return (
    <>
      <PageHeader
        title={t("archive.teamTitle", { team: name })}
        crumbs={[name, t("team.archive")]}
      />
      <div className="min-h-0 flex-1 overflow-y-auto">
        {query.error && (
          <EmptyState title={t("archive.loadFailed")}>{errorMessage(query.error)}</EmptyState>
        )}
        {empty && (
          <EmptyState title={t("archive.empty")}>
            {t("archive.kept", { count: data.kept_days })}
          </EmptyState>
        )}
        {data && (
          <>
            <Section title={t("archive.deleted")}>
              {data.deleted.map(({ issue: i, at }) => (
                <Row
                  key={i.id}
                  name={i.identifier}
                  note={t("archive.daysLeft", {
                    count: Math.max(
                      1,
                      Math.ceil((at + data.kept_days * DAY_MS - Date.now()) / DAY_MS),
                    ),
                  })}
                  onRestore={() => restore.mutate({ path: { ws, issue: i.id } })}
                >
                  {issue(i.identifier, i.title)}
                </Row>
              ))}
            </Section>
            <Section title={t("archive.issues")}>
              {data.issues.map(({ issue: i, at }) => (
                <Row
                  key={i.id}
                  name={i.identifier}
                  note={at ? formatDate(at) : ""}
                  onRestore={() => restore.mutate({ path: { ws, issue: i.id } })}
                >
                  {issue(i.identifier, i.title)}
                </Row>
              ))}
            </Section>
            <Section title={t("archive.projects")}>
              {data.projects.map((p) => (
                <Row
                  key={p.id}
                  name={p.name}
                  note={formatDate(p.at)}
                  onRestore={() => send(unarchive("project", p.id))}
                >
                  {named(p.name)}
                </Row>
              ))}
            </Section>
            <Section title={t("archive.cycles")}>
              {data.cycles.map((c) => (
                <Row
                  key={c.id}
                  name={c.name}
                  note={formatDate(c.at)}
                  onRestore={() => {
                    const mark = cycleMarks.data?.find((m) => m.cycle_id === c.id);
                    if (mark) send(remove("cycle_archive", mark.id));
                  }}
                >
                  {named(c.name)}
                </Row>
              ))}
            </Section>
          </>
        )}
      </div>
    </>
  );
}

function Section({ title, children }: { title: string; children: ReactNode[] }) {
  if (children.length === 0) return null;
  return (
    <section aria-label={title}>
      <h2 className="flex h-9 items-center gap-2 bg-group-header px-5 font-medium text-fg-secondary">
        {title}
        <span className="font-normal text-fg-tertiary">{children.length}</span>
      </h2>
      <ul>{children}</ul>
    </section>
  );
}

function Row({
  name,
  note,
  onRestore,
  children,
}: {
  name: string;
  note: string;
  onRestore: () => void;
  children: ReactNode;
}) {
  return (
    <li className="flex h-11 items-center gap-3 border-b border-subtle px-5">
      {children}
      <span className="shrink-0 text-xs text-fg-tertiary">{note}</span>
      <Button
        size="xs"
        variant="outline"
        aria-label={t("archive.restoreName", { name })}
        onClick={onRestore}
      >
        {t("issue.restore")}
      </Button>
    </li>
  );
}
