/** What hangs off an issue: sub-issues, relations, files and code. */
import { cn } from "cn";
import {
  Bug,
  GitBranch,
  GitCommitHorizontal,
  GitMerge,
  GitPullRequest,
  GitPullRequestClosed,
  GitPullRequestDraft,
} from "lucide-react";
import type { IssueDetail } from "@/api/generated";
import { LinkedDocuments } from "@/features/documents/linked-documents";
import { AttachmentsSection } from "./attachments-section";
import { gitIcon, gitShort, gitState, orderLinks } from "./git-state";
import { IssueReference } from "./issue-reference";
import { RELATIONS } from "./relations";
import { Section } from "./section";
import { SubIssuesSection } from "./sub-issues-section";
import type { useIssueActions } from "./use-issue-actions";

const GIT_ICONS = {
  "pull-request": GitPullRequest,
  draft: GitPullRequestDraft,
  merged: GitMerge,
  closed: GitPullRequestClosed,
  commit: GitCommitHorizontal,
  branch: GitBranch,
  issue: Bug,
};

export function RelatedSections({
  detail,
  actions,
}: {
  detail: IssueDetail;
  actions: ReturnType<typeof useIssueActions>;
}) {
  const { issue, relations, attachments, code_links } = detail;
  return (
    <>
      <SubIssuesSection detail={detail} onPlace={actions.placeSubIssue} />
      {relations.length > 0 && (
        <Section title="Relations">
          {relations.map((r) => (
            <IssueReference
              key={r.id}
              issue={r.issue}
              note={RELATIONS[r.kind]}
              remove={{
                label: `Remove the relation with ${r.issue.identifier}`,
                run: () => actions.unrelate(r.id),
              }}
            />
          ))}
        </Section>
      )}
      <AttachmentsSection files={attachments} />
      <LinkedDocuments quiet about={{ issue_id: issue.id, team_id: issue.team_id }} />
      {code_links.length > 0 && (
        <Section title="Code">
          {orderLinks(code_links).map((link) => {
            const { label, color } = gitState(link.kind, link.state);
            const Icon = GIT_ICONS[gitIcon(link.kind, link.state)];
            return (
              <a
                key={link.id}
                href={/^https?:/.test(link.url) ? link.url : undefined}
                target="_blank"
                rel="noreferrer"
                className="flex h-(--size-sub-row-h) items-center gap-2.5 rounded-md px-2 hover:bg-row-hover"
              >
                <Icon size={14} className={cn("shrink-0", color)} aria-hidden />
                <span
                  className="max-w-45 shrink-0 truncate font-mono text-xs text-fg-meta"
                  title={`${link.repo} ${link.reference}`}
                >
                  {gitShort(link)}
                </span>
                <span className="truncate text-fg">{link.title}</span>
                <span className="ml-auto shrink-0 text-xs text-fg-tertiary">{label}</span>
              </a>
            );
          })}
        </Section>
      )}
    </>
  );
}
