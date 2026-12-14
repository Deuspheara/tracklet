/** Search issues and their comments, projects, initiatives and documents. */

import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { Link, useNavigate } from "@tanstack/react-router";
import { FileText, Search, Target } from "lucide-react";
import { type ReactNode, useDeferredValue, useState } from "react";
import { errorMessage } from "@/api/errors";
import { listIssuesOptions } from "@/api/generated/@tanstack/react-query.gen";
import { useRecords } from "@/api/records";
import { EmptyState } from "@/components/tracklet/empty-state";
import { StatusIcon } from "@/components/tracklet/status-icon";
import { ProjectIcon } from "@/features/avatars/icons";
import { titleOf, useDocuments } from "@/features/documents/queries";
import { RECENT_FIRST } from "@/features/issues/display/model";
import { PageHeader } from "@/features/shell/page-header";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { matches } from "./matches";
import { recentSearches, rememberSearch } from "./recent";

const ROW = "flex h-11 items-center gap-3 border-b border-subtle px-6 hover:bg-row-hover";
/** Fewer letters match too much to be worth asking. */
const LEAST = 2;

export function SearchPage({ words = "" }: { words?: string }) {
  const { slug } = useWorkspace();
  const navigate = useNavigate();
  const [query, setQuery] = useState(words);
  const asked = useDeferredValue(query.trim());
  // The address keeps what is searched, so a result can be gone back from.
  const change = (next: string) => {
    setQuery(next);
    void navigate({
      to: "/$slug/search",
      params: { slug },
      search: { q: next || undefined },
      replace: true,
    });
  };

  return (
    <>
      <PageHeader crumbs={[t("search.title")]} />
      <div className="flex shrink-0 items-center gap-3 border-b border-subtle px-6">
        <Search size={16} className="text-fg-tertiary" aria-hidden />
        <input
          type="search"
          aria-label={t("nav.search")}
          // biome-ignore lint/a11y/noAutofocus: the page is for typing in this
          autoFocus
          placeholder={t("search.hint")}
          value={query}
          onChange={(e) => change(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter" && asked.length >= LEAST) rememberSearch(asked);
          }}
          className="h-12 flex-1 bg-transparent text-title outline-none placeholder:text-fg-quaternary"
        />
      </div>
      <div className="min-h-0 flex-1 overflow-y-auto">
        {asked.length >= LEAST ? (
          <Results words={asked} onOpen={() => rememberSearch(asked)} />
        ) : (
          <Recent onPick={change} />
        )}
      </div>
    </>
  );
}

function Recent({ onPick }: { onPick: (words: string) => void }) {
  const recent = recentSearches();
  if (recent.length === 0) {
    return <EmptyState title={t("search.type")} icon={<Search size={32} strokeWidth={1.25} />} />;
  }
  return (
    <section aria-label={t("search.recent")}>
      <Heading>{t("search.recent")}</Heading>
      <ul>
        {recent.map((words) => (
          <li key={words}>
            <button type="button" onClick={() => onPick(words)} className={`${ROW} w-full`}>
              <Search size={14} className="text-fg-tertiary" />
              <span className="truncate text-fg">{words}</span>
            </button>
          </li>
        ))}
      </ul>
    </section>
  );
}

function Results({ words, onOpen }: { words: string; onOpen: () => void }) {
  const { id: ws, slug, directory, lookups } = useWorkspace();
  const issues = useQuery({
    ...listIssuesOptions({ path: { ws }, query: { q: words, limit: 50, display: RECENT_FIRST } }),
    placeholderData: keepPreviousData,
  });
  const initiatives = useRecords("initiative");
  const { documents } = useDocuments();
  const projects = directory.projects.filter((p) => matches(p.name, words));
  const goals = (initiatives.data ?? []).filter(
    (i) => i.archived_at === null && matches(`${i.name} ${i.summary}`, words),
  );
  const written = documents.filter((d) =>
    matches(
      `${d.title} ${d.content.lines
        .flatMap((l) => l.spans ?? [])
        .map((s) => s.text)
        .join(" ")}`,
      words,
    ),
  );
  const found = issues.data?.items ?? [];
  const nothing = !found.length && !projects.length && !goals.length && !written.length;
  if (nothing && issues.error) return <EmptyState title={errorMessage(issues.error)} />;
  if (nothing && !issues.isFetching) return <EmptyState title={t("pick.nothing")} />;

  return (
    // Following any result keeps the words among the recent ones.
    // biome-ignore lint/a11y/useKeyWithClickEvents: the links inside take the keyboard
    // biome-ignore lint/a11y/noStaticElementInteractions: see above
    <div onClick={(e) => (e.target as Element).closest("a") && onOpen()}>
      <Found title={t("nav.issues")} count={issues.data?.total ?? 0}>
        {found.map((issue) => (
          <li key={issue.id}>
            <Link
              to="/$slug/issue/$identifier"
              params={{ slug, identifier: issue.identifier }}
              className={ROW}
            >
              <StatusIcon kind={lookups.states.get(issue.state_id)?.kind ?? 1} />
              <span className="font-mono text-xs text-fg-meta">{issue.identifier}</span>
              <span className="truncate font-medium text-fg">{issue.title}</span>
            </Link>
          </li>
        ))}
      </Found>
      <Found title={t("projects.title")} count={projects.length}>
        {projects.map((p) => (
          <li key={p.id}>
            <Link to="/$slug/project/$id/overview" params={{ slug, id: p.id }} className={ROW}>
              <ProjectIcon project={p} size={15} />
              <span className="truncate font-medium text-fg">{p.name}</span>
            </Link>
          </li>
        ))}
      </Found>
      <Found title={t("nav.initiatives")} count={goals.length}>
        {goals.map((i) => (
          <li key={i.id}>
            <Link to="/$slug/initiative/$id" params={{ slug, id: i.id }} className={ROW}>
              <Target size={15} style={{ color: i.color }} />
              <span className="truncate font-medium text-fg">{i.name}</span>
            </Link>
          </li>
        ))}
      </Found>
      <Found title={t("doc.title")} count={written.length}>
        {written.map((d) => (
          <li key={d.id}>
            <Link to="/$slug/document/$id" params={{ slug, id: d.id }} className={ROW}>
              <FileText size={15} className="text-fg-tertiary" />
              <span className="truncate font-medium text-fg">{titleOf(d)}</span>
            </Link>
          </li>
        ))}
      </Found>
    </div>
  );
}

function Heading({ children }: { children: ReactNode }) {
  return (
    <h2 className="flex h-9 items-center gap-2 bg-group px-6 font-medium text-fg-secondary">
      {children}
    </h2>
  );
}

function Found({ title, count, children }: { title: string; count: number; children: ReactNode }) {
  if (count === 0) return null;
  return (
    <section aria-label={title}>
      <Heading>
        {title}
        <span className="font-normal text-fg-tertiary">{count}</span>
      </Heading>
      <ul>{children}</ul>
    </section>
  );
}
