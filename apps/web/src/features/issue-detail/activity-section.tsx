import { useState } from "react";
import type { DescriptionVersion, IssueDetail } from "@/api/generated";
import { Avatar } from "@/components/tracklet/avatar";
import { signatureWords } from "@/features/agent/signed";
import { useWorkspace } from "@/features/workspace/context";
import { userName } from "@/features/workspace/lookups";
import { t } from "@/i18n";
import { ago } from "@/lib/dates";
import { CommentThread } from "./comment-card";
import { CommentComposer } from "./comment-composer";
import { DescriptionHistoryDialog } from "./description-history-dialog";
import { buildFeed, describeChange, describeEdit } from "./feed";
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
      <h2 className="mb-3 text-title font-semibold text-fg">{t("issue.activity")}</h2>
      <ol className="flex flex-col gap-2">
        {buildFeed(detail).map((item) => {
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
              <li key={v.id} className="flex items-center gap-2.5 py-1 pl-2 text-fg-tertiary">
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
          const name = item.kind === "created" ? userName(lookups, item.by) : item.event.actor_name;
          const signed = signatureWords(
            item.kind === "created" ? detail.created_signature : item.event.signature,
          );
          return (
            <li
              key={item.kind === "created" ? "created" : item.event.id}
              className="flex items-center gap-2.5 py-1 pl-2 text-fg-tertiary"
            >
              <Avatar name={name} size={16} />
              <p className="min-w-0">
                <span className="text-fg-secondary">{name}</span>{" "}
                {item.kind === "created" ? t("feed.created") : describeChange(item.event)}
                <span className="ml-1.5">· {ago(item.at)}</span>
                {signed && <span className="block break-words text-xs">{signed}</span>}
              </p>
            </li>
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
