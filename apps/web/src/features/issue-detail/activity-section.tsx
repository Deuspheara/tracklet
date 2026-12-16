import { useState } from "react";
import type { DescriptionVersion, IssueDetail } from "@/api/generated";
import { Avatar } from "@/components/tracklet/avatar";
import { signatureWords } from "@/features/agent/signed";
import { signatureWords } from "@/features/agent/signed";
import { useWorkspace } from "@/features/workspace/context";
import { userName } from "@/features/workspace/lookups";
import { t } from "@/i18n";
import { ago } from "@/lib/dates";
import { CommentThread } from "./comment-card";
import { CommentComposer } from "./comment-composer";
import { DescriptionHistoryDialog } from "./description-history-dialog";
import { ChangeLine, EventLine } from "./event-line";
import { buildFeed, describeEdit, mergeEvents } from "./feed";
import { SubscribeButton } from "./subscribe-button";
import type { useIssueActions } from "./use-issue-actions";

export function ActivitySection({
  detail,
  actions,
}: {
  detail: IssueDetail;
  actions: ReturnType<typeof useIssueActions>;
}) {
  const { lookups } = useWorkspace();
  const [opened, setOpened] = useState<DescriptionVersion | null>(null);
  return (
    <section aria-label={t("issue.activity")} className="mt-10">
      <div className="mb-3 flex items-center justify-between">
        <h2 className="text-title font-medium text-fg">{t("issue.activity")}</h2>
        <div className="flex items-center gap-2.5">
          <SubscribeButton detail={detail} />
          <div className="flex -space-x-1.5">
            {[...new Set([detail.issue.creator_id, detail.issue.assignee_id])].map(
              (id) =>
                id && (
                  <Avatar
                    key={id}
                    name={userName(lookups, id)}
                    user={lookups.users.get(id)}
                    size={20}
                    className="ring-2 ring-canvas"
                  />
                ),
            )}
          </div>
        </div>
      </div>
      <ol className="flex flex-col gap-2">
        {mergeEvents(buildFeed(detail)).map((item) => {
          if (item.kind === "thread") {
            return (
              <li key={item.comment.id} className="-mx-3">
                <CommentThread comment={item.comment} replies={item.replies} actions={actions} />
              </li>
            );
          }
          if (item.kind === "description") {
            const v = item.version;
            return (
              <li
                key={v.id}
                className="flex min-h-6 items-center gap-2 pl-2.5 text-xs text-fg-tertiary"
              >
                <Avatar name={v.author_name} size={16} />
                <p className="min-w-0">
                  <span className="text-fg-secondary">{v.author_name}</span>{" "}
                  <button
                    type="button"
                    onClick={() => setOpened(v)}
                    className="rounded-sm hover:text-fg hover:underline"
                    aria-label={t("feed.showChanges", {
                      edit: describeEdit(v),
                      added: v.added,
                      removed: v.removed,
                    })}
                  >
                    {describeEdit(v)}, <span className="text-ok">+{v.added}</span>{" "}
                    <span className="text-danger">−{v.removed}</span>
                  </button>
                  <span className="ml-1.5">· {ago(item.at)}</span>
                </p>
              </li>
            );
          }
          if (item.kind === "events") {
            return <ChangeLine key={item.events[0]?.id} events={item.events} at={item.at} />;
          }
          const name = userName(lookups, item.by);
          return (
            <EventLine
              key="created"
              lead={<Avatar name={name} size={16} />}
              name={name}
              at={item.at}
              signed={signatureWords(detail.created_signature)}
            >
              {t("feed.created")}
            </EventLine>
          );
        })}
      </ol>
      {opened && (
        <DescriptionHistoryDialog
          issueId={detail.issue.id}
          // The newest of a stretch still being written comes from the page, not the click.
          version={detail.description_versions.find((v) => v.id === opened.id) ?? opened}
          onClose={() => setOpened(null)}
        />
      )}
      <div className="-mx-3 mt-3">
        <CommentComposer
          placeholder={t("comment.leave")}
          busy={actions.commenting}
          onFiles={actions.attach}
          onSend={(lines) => actions.comment(lines)}
        />
      </div>
    </section>
  );
}
