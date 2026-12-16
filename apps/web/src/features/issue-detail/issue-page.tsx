import { useQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { ChevronLeft, FilePlus, Link2, Maximize2, Paperclip } from "lucide-react";
import type { ReactNode } from "react";
import { errorStatus } from "@/api/errors";
import type { IssueDetail } from "@/api/generated";
import { getIssueOptions } from "@/api/generated/@tanstack/react-query.gen";
import { EmptyState } from "@/components/tracklet/empty-state";
import { IconButton } from "@/components/tracklet/icon-button";
import { Button } from "@/components/ui/button";
import { Skeleton } from "@/components/ui/skeleton";
import { useDocumentCreation } from "@/features/documents/queries";
import { FavoriteButton } from "@/features/favorites/favorite-button";
import { pickFiles } from "@/features/files/types";
import { openPick } from "@/features/issue-commands/pick-store";
import { useIssueSubject } from "@/features/issue-commands/subject";
import type { Subject } from "@/features/issue-commands/types";
import { useUpdateIssue } from "@/features/issues/mutations";
import { useAnnounce } from "@/features/presence/use-announce";
import { Viewers } from "@/features/presence/viewers";
import { PageHeader } from "@/features/shell/page-header";
import { useForm } from "@/features/shell/use-form";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { ActivitySection } from "./activity-section";
import { AttachmentsSection } from "./attachments-section";
import { DescriptionSection } from "./description-section";
import { IssueActionsMenu } from "./issue-actions-menu";
import { IssueReference } from "./issue-reference";
import { IssueStepper } from "./issue-stepper";
import { PropertiesPanel } from "./properties-panel";
import { PropertyChips } from "./property-chips";
import { Reactions } from "./reactions";
import { RelatedSections } from "./related-sections";
import { TitleField } from "./title-field";
import { useIssueActions } from "./use-issue-actions";

/** An issue shown beside a list (tablets) rather than as a page of its own. */
export interface Pane {
  /** Back to the list, when the issue took its place. */
  onBack?: () => void;
}

/** What starts the header of an issue in a pane: a way back, or nothing beside the list. */
function paneLead(pane?: Pane): ReactNode | undefined {
  if (!pane) return undefined;
  return pane.onBack ? (
    <IconButton label={t("issue.back")} onClick={pane.onBack}>
      <ChevronLeft size={16} />
    </IconButton>
  ) : null;
}

export function IssuePage({ identifier, pane }: { identifier: string; pane?: Pane }) {
  const { id: ws } = useWorkspace();
  const query = useQuery(getIssueOptions({ path: { ws, issue: identifier } }));
  if (query.data) {
    // Another issue is another page: its editors start afresh.
    return (
      <Issue key={query.data.issue.id} identifier={identifier} detail={query.data} pane={pane} />
    );
  }
  const missing = errorStatus(query.error) === 404;
  return (
    <>
      <PageHeader crumbs={[identifier]} lead={paneLead(pane)} />
      {query.isPending ? (
        <div
          role="status"
          aria-label={t("issue.loading")}
          className="mx-auto mt-12 w-full max-w-(--size-content-max) px-6"
        >
          <Skeleton className="mb-6 h-7 w-2/3" />
          <Skeleton className="mb-3 h-3 w-full" />
          <Skeleton className="h-3 w-4/5" />
        </div>
      ) : (
        <EmptyState title={missing ? t("issue.notFound") : t("issue.loadFailed")}>
          {missing ? (
            t("issue.gone")
          ) : (
            <Button variant="outline" onClick={() => void query.refetch()}>
              {t("common.retry")}
            </Button>
          )}
        </EmptyState>
      )}
    </>
  );
}

function Issue({
  identifier,
  detail,
  pane,
}: {
  identifier: string;
  detail: IssueDetail;
  pane?: Pane;
}) {
  const { slug, lookups } = useWorkspace();
  // On a tablet the properties follow the room the issue has, not the window: chips under the
  // title below 760px, the rail beside the text from there.
  const form = useForm();
  const fluid = pane !== undefined || form === "tablet";
  const update = useUpdateIssue();
  const { issue } = detail;
  const actions = useIssueActions(identifier, issue.id);
  const typed = useAnnounce(issue.id);
  const createDocument = useDocumentCreation();
  const subject: Subject = {
    issues: [issue],
    place: "issue",
    own: { delete: actions.trash, archive: actions.archive, duplicate: actions.duplicate },
    following: detail.subscription.subscribed,
  };
  useIssueSubject(subject);
  const team = lookups.teams.get(issue.team_id);
  const project = issue.project_id ? lookups.projects.get(issue.project_id) : undefined;

  return (
    <>
      <PageHeader
        title={`${issue.identifier} ${issue.title}`}
        crumbs={[
          team?.name ?? t("projects.team"),
          <Link key="list" to="/$slug/team/$key" params={{ slug, key: team?.key ?? "" }}>
            {t("projects.issues")}
          </Link>,
          ...(project
            ? [
                <Link key="project" to="/$slug/project/$id" params={{ slug, id: project.id }}>
                  {project.name}
                </Link>,
              ]
            : []),
          <span key="issue">
            {issue.identifier} <span className="max-md:hidden">{issue.title}</span>
          </span>,
        ]}
        lead={paneLead(pane)}
        after={
          <>
            <FavoriteButton
              kind="issue"
              id={issue.id}
              label={`${issue.identifier} ${issue.title}`}
            />
            <IssueActionsMenu
              subject={subject}
              deleted={detail.deleted}
              onRestore={actions.restore}
            />
            <Viewers issueId={issue.id} />
          </>
        }
        actions={
          <>
            {pane && (
              <Link
                to="/$slug/issue/$identifier"
                params={{ slug, identifier: issue.identifier }}
                aria-label={t("issue.openPage")}
                title={t("issue.openPage")}
                className="ui-button flex size-7 items-center justify-center rounded-full text-fg-tertiary hover:bg-row-hover hover:text-fg"
              >
                <Maximize2 size={14} />
              </Link>
            )}
            <IssueStepper identifier={issue.identifier} />
          </>
        }
      />
      {/* The rail sits beside the text, or under it in a narrow window. */}
      <div className={fluid ? FLUID.frame : PAGE.frame}>
        <div className={fluid ? FLUID.body : PAGE.body}>
          <div className={fluid ? FLUID.text : PAGE.text}>
            {/* Whatever is typed in the issue's texts is told to whoever else has it open. */}
            <article
              className="mx-auto w-full max-w-[856px] px-6 pt-16 pb-11 min-[1100px]:px-12"
              onInput={typed}
            >
              {detail.deleted && (
                <div
                  role="status"
                  className="mb-4 flex items-center justify-between rounded-lg border border-subtle bg-raised px-3 py-2"
                >
                  <span className="text-fg-secondary">{t("issue.deleted")}</span>
                  <Button size="sm" variant="outline" onClick={actions.restore}>
                    {t("issue.restore")}
                  </Button>
                </div>
              )}
              <TitleField title={issue.title} onSave={(title) => update(issue.id, { title })} />
              {fluid && (
                <div className="@min-[760px]:hidden">
                  <PropertyChips issue={issue} onChange={(patch) => update(issue.id, patch)} />
                </div>
              )}
              {detail.parent && (
                <div className="-mx-2 mt-1">
                  <IssueReference
                    issue={detail.parent}
                    note={t("issue.subOf")}
                    remove={{
                      label: t("issue.removeParentLink"),
                      run: () => update(issue.id, { parent_id: null }),
                    }}
                  />
                </div>
              )}
              <div className="mt-[27px]">
                <DescriptionSection
                  issue={identifier}
                  description={detail.description}
                  onFiles={actions.attach}
                />
              </div>
              <AttachmentsSection issueId={issue.id} files={detail.attachments} />
              <div className="mt-[26px] flex items-center gap-1 px-1.5">
                <Reactions
                  reactions={detail.reactions}
                  onToggle={(emoji) => actions.react(emoji)}
                />
                <span className="flex gap-1">
                  <IconButton
                    label={t("issue.attach")}
                    onClick={() => void pickFiles().then(actions.attach)}
                  >
                    <Paperclip size={15} />
                  </IconButton>
                  <IconButton
                    label={t("relation.addRelated")}
                    onClick={() => openPick("related", [issue])}
                  >
                    <Link2 size={15} />
                  </IconButton>
                  <IconButton
                    label={t("issue.addDocument")}
                    onClick={() =>
                      void createDocument({ issue_id: issue.id, team_id: issue.team_id })
                    }
                  >
                    <FilePlus size={15} />
                  </IconButton>
                </span>
              </div>
              <RelatedSections detail={detail} actions={actions} />
              <ActivitySection detail={detail} actions={actions} />
            </article>
          </div>
          <aside aria-label={t("projects.properties")} className={fluid ? FLUID.rail : PAGE.rail}>
            <PropertiesPanel
              issue={issue}
              milestoneId={issue.milestone_id ?? null}
              parent={detail.parent}
              onChange={(patch) => update(issue.id, patch)}
            />
          </aside>
        </div>
      </div>
    </>
  );
}

/** The issue's own page on a phone or desktop: the rail moves beside the text from `lg`. */
const PAGE = {
  frame: "contents",
  body: "flex min-h-0 flex-1 flex-col overflow-y-auto lg:flex-row lg:overflow-hidden",
  text: "min-w-0 flex-1 lg:overflow-y-auto",
  rail: "shrink-0 border-t border-subtle lg:w-[clamp(var(--size-props-w),34%,440px)] lg:overflow-y-auto lg:border-t-0",
};

/**
 * On a tablet, by the room the issue has: chips under the title and the rail under the text, then
 * the rail beside the text from 760px.
 */
const FLUID = {
  frame: "@container flex min-h-0 flex-1 flex-col",
  body: "flex min-h-0 flex-1 flex-col overflow-y-auto @min-[760px]:flex-row @min-[760px]:overflow-hidden",
  text: "min-w-0 flex-1 @min-[760px]:overflow-y-auto",
  rail: "shrink-0 border-t border-subtle @min-[760px]:w-(--size-props-w) @min-[760px]:overflow-y-auto @min-[760px]:border-t-0 @min-[760px]:border-l",
};
