/** Every document you can read, or one team's, and the templates to start from. */

import { Link } from "@tanstack/react-router";
import { ChevronDown, FileText, Plus } from "lucide-react";
import { errorMessage } from "@/api/errors";
import type { DocumentRecord } from "@/api/records.gen";
import { EmptyState } from "@/components/tracklet/empty-state";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { PageHeader } from "@/features/shell/page-header";
import { useWorkspace } from "@/features/workspace/context";
import { userName } from "@/features/workspace/lookups";
import { t } from "@/i18n";
import { formatDate } from "@/lib/dates";
import { titleOf, useDocuments, useNewDocument } from "./queries";

export function DocumentsPage({ teamKey }: { teamKey?: string }) {
  const { lookups } = useWorkspace();
  const team = teamKey ? lookups.teamsByKey.get(teamKey.toUpperCase()) : undefined;
  const { documents, isPending, error } = useDocuments();
  const { create, isPending: creating } = useNewDocument();
  const here = documents.filter((d) => !team || d.team_id === team.id);
  const written = here.filter((d) => !d.is_template);
  const templates = documents.filter(
    (d) => d.is_template && (!d.team_id || !team || d.team_id === team.id),
  );

  return (
    <>
      <PageHeader
        title={team ? t("documents.teamTitle", { team: team.name }) : t("doc.title")}
        crumbs={team ? [team.name, t("doc.title")] : [t("doc.title")]}
        actions={
          <>
            <Button
              size="sm"
              variant="outline"
              disabled={creating}
              onClick={() => void create({ team_id: team?.id })}
            >
              <Plus /> {t("doc.new")}
            </Button>
            {templates.length > 0 && (
              <DropdownMenu>
                <DropdownMenuTrigger
                  aria-label={t("documents.fromTemplate")}
                  className="ui-button flex size-7 items-center justify-center rounded-full text-fg-tertiary hover:bg-popover-hover hover:text-fg"
                >
                  <ChevronDown size={14} />
                </DropdownMenuTrigger>
                <DropdownMenuContent align="end" className="w-56">
                  {templates.map((template) => (
                    <DropdownMenuItem
                      key={template.id}
                      onClick={() =>
                        void create({
                          team_id: team?.id ?? template.team_id,
                          title: template.title,
                          content: template.content.lines,
                        })
                      }
                    >
                      {titleOf(template)}
                    </DropdownMenuItem>
                  ))}
                </DropdownMenuContent>
              </DropdownMenu>
            )}
          </>
        }
      />
      <div className="min-h-0 flex-1 overflow-y-auto">
        {error && <EmptyState title={t("documents.loadFailed")}>{errorMessage(error)}</EmptyState>}
        {!isPending && !error && written.length === 0 && templates.length === 0 && (
          <EmptyState title={t("documents.empty")} icon={<FileText size={32} strokeWidth={1.25} />}>
            {t("documents.emptyNote")}
          </EmptyState>
        )}
        <DocumentList label={t("doc.title")} documents={written} />
        {templates.length > 0 && (
          <>
            <h2 className="flex h-9 items-center bg-group px-6 font-medium text-fg-secondary">
              {t("documents.templates")}
            </h2>
            <DocumentList label={t("documents.templates")} documents={templates} />
          </>
        )}
      </div>
    </>
  );
}

export function DocumentList({ label, documents }: { label: string; documents: DocumentRecord[] }) {
  const { slug, lookups } = useWorkspace();
  return (
    <ul aria-label={label}>
      {documents.map((d) => {
        const where =
          (d.project_id && lookups.projects.get(d.project_id)?.name) ||
          (d.team_id && lookups.teams.get(d.team_id)?.name);
        return (
          <li key={d.id}>
            <Link
              to="/$slug/document/$id"
              params={{ slug, id: d.id }}
              className="mx-2 flex h-11 items-center gap-3 rounded-(--radius-item) px-4 hover:bg-row-hover"
            >
              <FileText size={15} className="shrink-0 text-fg-tertiary" />
              <span className="truncate font-medium text-fg">{titleOf(d)}</span>
              <span className="ml-auto shrink-0 text-xs text-fg-tertiary">
                {where && `${where} · `}
                {userName(lookups, d.creator_id)} · {formatDate(d.created_at)}
              </span>
            </Link>
          </li>
        );
      })}
    </ul>
  );
}
