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
import type { IssueBranch, IssueDetail } from "@/api/generated";
import { LinkedDocuments } from "@/features/documents/linked-documents";
import { useWorkspace } from "@/features/workspace/context";
import { userName } from "@/features/workspace/lookups";
import { t } from "@/i18n";
import { AttachmentsSection } from "./attachments-section";
import { chipColor, chipLabel, gitIcon, gitShort, gitState, orderLinks } from "./git-state";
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
  const { issue, relations, attachments, code_links, branches } = detail;
  return (
    <>
      <SubIssuesSection detail={detail} onPlace={actions.placeSubIssue} />
      {relations.length > 0 && (
        <Section title={t("issue.relations")}>
          {relations.map((r) => (
            <IssueReference
              key={r.id}
              issue={r.issue}
              note={RELATIONS[r.kind]}
              remove={{
                label: t("issue.removeRelation", { identifier: r.issue.identifier }),
                run: () => actions.unrelate(r.id),
              }}
            />
          ))}
        </Section>
      )}
      <AttachmentsSection issueId={issue.id} files={attachments} />
      <LinkedDocuments quiet about={{ issue_id: issue.id, team_id: issue.team_id }} />
      {(code_links.length > 0 || branches.length > 0) && (
        <Section title={t("issue.code")}>
          {branches.map((b) => (
            <BranchRow key={b.id} branch={b} />
          ))}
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

/**
 * The branch someone (most often an agent) works on for the issue, with its chip: what a linked
 * pull or merge request says, else what they said (TRK-208). Opens the request when one decided.
 */
function BranchRow({ branch }: { branch: IssueBranch }) {
  const { lookups } = useWorkspace();
  const who = userName(lookups, branch.user_id);
  const href = branch.link_url && /^https?:/.test(branch.link_url) ? branch.link_url : undefined;
  const where = branch.repo ? `${branch.repo} ${branch.branch}` : branch.branch;
  const Row = href ? "a" : "div";
  return (
    <Row
      {...(href ? { href, target: "_blank", rel: "noreferrer" } : {})}
      aria-label={t("issue.worksOn", { who, branch: branch.branch, state: chipLabel(branch.chip) })}
      className={cn(
        "flex h-(--size-sub-row-h) items-center gap-2.5 rounded-md px-2",
        href && "hover:bg-row-hover",
      )}
    >
      <GitBranch size={14} className={cn("shrink-0", chipColor(branch.chip))} aria-hidden />
      <span className="max-w-60 shrink-0 truncate font-mono text-xs text-fg-meta" title={where}>
        {branch.branch}
      </span>
      <span className="truncate text-fg-secondary">{who}</span>
      <span
        className={cn(
          "ml-auto shrink-0 rounded-full bg-control px-2 py-0.5 text-xs",
          chipColor(branch.chip),
        )}
      >
        {chipLabel(branch.chip)}
      </span>
    </Row>
  );
}
