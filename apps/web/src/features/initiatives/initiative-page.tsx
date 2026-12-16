/** An initiative's goal, projects and updates, with its properties beside. */

import { Link, useNavigate } from "@tanstack/react-router";
import { useState } from "react";
import { update, useWrite } from "@/api/records";
import { EmptyState } from "@/components/tracklet/empty-state";
import { EditableText } from "@/components/tracklet/form";
import { Textarea } from "@/components/ui/textarea";
import { SiblingKeys } from "@/features/commands/sibling-keys";
import { FavoriteButton } from "@/features/favorites/favorite-button";
import { percent } from "@/features/projects/status";
import { PageHeader } from "@/features/shell/page-header";
import { Updates } from "@/features/updates/updates";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { ProjectsSection } from "./projects-section";
import { InitiativeProperties } from "./properties";
import { type Initiative, useInitiatives } from "./queries";

export function InitiativePage({ initiativeId }: { initiativeId: string }) {
  const { slug } = useWorkspace();
  const navigate = useNavigate();
  const { initiatives, projects, isPending } = useInitiatives();
  const initiative = initiatives.find((i) => i.id === initiativeId);
  const list = () => void navigate({ to: "/$slug/initiatives", params: { slug } });

  return (
    <>
      <PageHeader
        crumbs={[
          <Link key="all" to="/$slug/initiatives" params={{ slug }}>
            {t("nav.initiatives")}
          </Link>,
          initiative?.name ?? t("initiatives.initiative"),
        ]}
        actions={
          initiative && (
            <>
              <SiblingKeys kind="initiative" id={initiative.id} />
              <FavoriteButton kind="initiative" id={initiative.id} label={initiative.name} />
            </>
          )
        }
      />
      {initiative ? (
        <div className="flex min-h-0 flex-1 flex-col overflow-y-auto lg:flex-row lg:overflow-hidden">
          <div className="min-w-0 flex-1 lg:overflow-y-auto">
            <article className="mx-auto w-full max-w-[808px] px-6 pt-8 pb-16">
              <Goal key={initiative.id} initiative={initiative} />
              <ProjectsSection initiativeId={initiative.id} projects={projects} />
              <Updates key={initiative.id} about={{ initiative_id: initiative.id }} />
            </article>
          </div>
          <aside
            aria-label={t("projects.properties")}
            className="shrink-0 border-t border-subtle lg:w-[260px] lg:overflow-y-auto lg:border-t-0 lg:border-l lg:bg-raised"
          >
            <InitiativeProperties initiative={initiative} all={initiatives} onArchived={list} />
          </aside>
        </div>
      ) : (
        !isPending && <EmptyState title={t("initiatives.notFound")} />
      )}
    </>
  );
}

function Goal({ initiative }: { initiative: Initiative }) {
  const { send } = useWrite();
  const [description, setDescription] = useState<string | null>(null);
  const { done, total } = initiative.progress;
  const change = (fields: Parameters<typeof update<"initiative">>[2]) =>
    send(update("initiative", initiative.id, fields));
  return (
    <>
      <EditableText
        aria-label={t("initiatives.name")}
        className="h-10 w-full border-transparent bg-transparent px-0 text-heading font-semibold"
        value={initiative.name}
        onSave={(name) => change({ name })}
      />
      <EditableText
        aria-label={t("projects.summary")}
        placeholder={t("projects.summaryHint")}
        required={false}
        className="w-full border-transparent bg-transparent px-0"
        value={initiative.summary}
        onSave={(summary) => change({ summary })}
      />
      <Textarea
        aria-label={t("issue.description")}
        placeholder={t("initiatives.goalHint")}
        className="mt-3 min-h-24"
        value={description ?? initiative.description}
        onChange={(e) => setDescription(e.target.value)}
        onBlur={() => {
          if (description !== null && description !== initiative.description) {
            change({ description });
          }
          setDescription(null);
        }}
      />
      <p className="mt-3 text-fg-secondary">
        {t("initiatives.progress", { done, total, percent: percent(done, total) })}
      </p>
    </>
  );
}
