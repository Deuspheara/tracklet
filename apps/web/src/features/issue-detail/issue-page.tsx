import { useQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { FilePlus, Paperclip } from "lucide-react";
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
import { useIssueSubject } from "@/features/issue-commands/subject";
import type { Subject } from "@/features/issue-commands/types";
import { useUpdateIssue } from "@/features/issues/mutations";
import { useAnnounce } from "@/features/presence/use-announce";
import { Viewers } from "@/features/presence/viewers";
import { PageHeader } from "@/features/shell/page-header";
import { useWorkspace } from "@/features/workspace/context";
import { ActivitySection } from "./activity-section";
import { DescriptionSection } from "./description-section";
import { IssueActionsMenu } from "./issue-actions-menu";
import { IssueReference } from "./issue-reference";
import { IssueStepper } from "./issue-stepper";
import { PropertiesPanel } from "./properties-panel";
import { Reactions } from "./reactions";
import { RelatedSections } from "./related-sections";
import { SubscribeButton } from "./subscribe-button";
import { TitleField } from "./title-field";
import { useIssueActions } from "./use-issue-actions";

export function IssuePage({ identifier }: { identifier: string }) {
  const { id: ws } = useWorkspace();
  const query = useQuery(getIssueOptions({ path: { ws, issue: identifier } }));
  if (query.data) {
    // Another issue is another page: its editors start afresh.
    return <Issue key={query.data.issue.id} identifier={identifier} detail={query.data} />;
  }
  const missing = errorStatus(query.error) === 404;
  return (
    <>
      <PageHeader crumbs={[identifier]} />
      {query.isPending ? (
        <div
          role="status"
          aria-label="Loading the issue"
          className="mx-auto mt-12 w-full max-w-(--size-content-max) px-6"
        >
          <Skeleton className="mb-6 h-7 w-2/3" />
          <Skeleton className="mb-3 h-3 w-full" />
          <Skeleton className="h-3 w-4/5" />
        </div>
      ) : (
        <EmptyState title={missing ? "Issue not found" : "The issue could not be loaded"}>
          {missing ? (
            "It may have been deleted, or it belongs to a team you are not in."
          ) : (
            <Button variant="outline" onClick={() => void query.refetch()}>
              Try again
            </Button>
          )}
        </EmptyState>
      )}
    </>
  );
}

function Issue({ identifier, detail }: { identifier: string; detail: IssueDetail }) {
  const { slug, lookups } = useWorkspace();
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

  return (
    <>
      <PageHeader
        crumbs={[
          team?.name ?? "Team",
          <Link key="list" to="/$slug/team/$key" params={{ slug, key: team?.key ?? "" }}>
            Issues
          </Link>,
          issue.identifier,
        ]}
        actions={
          <>
            <Viewers issueId={issue.id} />
            <IssueStepper identifier={issue.identifier} />
            <FavoriteButton
              kind="issue"
              id={issue.id}
              label={`${issue.identifier} ${issue.title}`}
            />
            <SubscribeButton detail={detail} />
            <IssueActionsMenu
              subject={subject}
              deleted={detail.deleted}
              onRestore={actions.restore}
            />
          </>
        }
      />
      {/* The rail sits beside the text, or under it in a narrow window. */}
      <div className="flex min-h-0 flex-1 flex-col overflow-y-auto lg:flex-row lg:overflow-hidden">
        <div className="min-w-0 flex-1 lg:overflow-y-auto">
          {/* Whatever is typed in the issue's texts is told to whoever else has it open. */}
          <article className="mx-auto w-full max-w-[808px] px-6 pt-10 pb-16" onInput={typed}>
            {detail.deleted && (
              <div
                role="status"
                className="mb-4 flex items-center justify-between rounded-lg border border-subtle bg-raised px-3 py-2"
              >
                <span className="text-fg-secondary">This issue is deleted.</span>
                <Button size="sm" variant="outline" onClick={actions.restore}>
                  Restore
                </Button>
              </div>
            )}
            <TitleField title={issue.title} onSave={(title) => update(issue.id, { title })} />
            {detail.parent && (
              <div className="-mx-2 mt-1">
                <IssueReference
                  issue={detail.parent}
                  note="Sub-issue of"
                  remove={{
                    label: "Remove the parent",
                    run: () => update(issue.id, { parent_id: null }),
                  }}
                />
              </div>
            )}
            <div className="mt-4">
              <DescriptionSection
                issue={identifier}
                description={detail.description}
                onFiles={actions.attach}
              />
            </div>
            <div className="flex items-center justify-between gap-2">
              <Reactions reactions={detail.reactions} onToggle={(emoji) => actions.react(emoji)} />
              <span className="flex">
                <IconButton
                  label="Attach files"
                  onClick={() => void pickFiles().then(actions.attach)}
                >
                  <Paperclip size={15} />
                </IconButton>
                <IconButton
                  label="Add a document"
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
        <aside
          aria-label="Properties"
          className="shrink-0 border-t border-subtle lg:w-[260px] lg:overflow-y-auto lg:border-t-0 lg:border-l lg:bg-raised"
        >
          <PropertiesPanel
            issue={issue}
            milestoneId={issue.milestone_id ?? null}
            parent={detail.parent}
            onChange={(patch) => update(issue.id, patch)}
          />
        </aside>
      </div>
    </>
  );
}
