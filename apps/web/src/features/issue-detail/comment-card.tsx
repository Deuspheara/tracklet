import { ChevronDown, ChevronRight, MoreHorizontal, Reply } from "lucide-react";
import { useState } from "react";
import type { IssueComment } from "@/api/generated";
import { Avatar } from "@/components/tracklet/avatar";
import { IconButton } from "@/components/tracklet/icon-button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { RichTextEditor } from "@/features/editor/lazy-editor";
import { LinkPreviews } from "@/features/link-previews/link-preview-card";
import { useWorkspace } from "@/features/workspace/context";
import { userName } from "@/features/workspace/lookups";
import { t } from "@/i18n";
import { ago } from "@/lib/dates";
import { CommentComposer } from "./comment-composer";
import { Reactions } from "./reactions";
import type { useIssueActions } from "./use-issue-actions";

type Actions = ReturnType<typeof useIssueActions>;

/** A comment in its card, its replies each in one of their own, indented. */
export function CommentThread({
  comment,
  replies,
  actions,
}: {
  comment: IssueComment;
  replies: IssueComment[];
  actions: Actions;
}) {
  const [replying, setReplying] = useState(false);
  // Folded for this look at the page, as on the desktop.
  const [folded, setFolded] = useState(false);
  return (
    <article className="flex flex-col gap-2">
      <div className={CARD}>
        <Comment
          comment={comment}
          actions={actions}
          onReply={() => {
            setFolded(false);
            setReplying(true);
          }}
        />
        {replies.length > 0 && (
          <button
            type="button"
            aria-expanded={!folded}
            className="flex w-full items-center gap-1.5 px-4 pb-3 text-xs text-fg-tertiary hover:text-fg"
            onClick={() => setFolded(!folded)}
          >
            {folded ? <ChevronRight size={13} /> : <ChevronDown size={13} />}
            {t(folded ? "comment.showReplies" : "comment.hideReplies", { count: replies.length })}
          </button>
        )}
      </div>
      {!folded &&
        replies.map((reply) => (
          <div key={reply.id} className={`ml-6 border-l-2 ${CARD}`}>
            <Comment comment={reply} actions={actions} />
          </div>
        ))}
      {replying && (
        <div className="ml-6">
          <CommentComposer
            autoFocus
            placeholder={t("comment.leaveReply")}
            busy={actions.commenting}
            onSend={(lines) => actions.comment(lines, comment.id).then(() => setReplying(false))}
            onFiles={actions.attach}
          />
        </div>
      )}
    </article>
  );
}

const CARD = "rounded-(--radius-card) border border-subtle bg-raised";

function Comment({
  comment,
  actions,
  onReply,
}: {
  comment: IssueComment;
  actions: Actions;
  onReply?: () => void;
}) {
  const { lookups, me, directory } = useWorkspace();
  const author = lookups.users.get(comment.author_id);
  const name = userName(lookups, comment.author_id);
  // The server decides; this only hides a menu that would be refused.
  const mayChange = comment.author_id === me || directory.me.role >= 2;
  const [editing, setEditing] = useState(false);
  return (
    <div className="group px-4 py-3">
      <header className="flex h-6 items-center gap-2">
        <Avatar name={name} agent={author?.is_agent} />
        <span className="font-medium text-fg">{name}</span>
        <time
          className="text-xs text-fg-tertiary"
          dateTime={new Date(comment.created_at).toISOString()}
        >
          {ago(comment.created_at)}
        </time>
        <div className="ml-auto flex items-center opacity-0 group-focus-within:opacity-100 group-hover:opacity-100">
          <Reactions reactions={[]} onToggle={(emoji) => actions.react(emoji, comment.id)} />
          {onReply && (
            <IconButton label={t("comment.reply")} onClick={onReply}>
              <Reply size={14} />
            </IconButton>
          )}
          {mayChange && (
            <DropdownMenu>
              <DropdownMenuTrigger
                aria-label={t("comment.actions")}
                className="ui-button flex size-7 items-center justify-center rounded-full text-fg-tertiary hover:bg-popover-hover"
              >
                <MoreHorizontal size={14} />
              </DropdownMenuTrigger>
              <DropdownMenuContent align="end" className="w-40">
                <DropdownMenuItem onClick={() => setEditing(true)}>
                  {t("comment.edit")}
                </DropdownMenuItem>
                <DropdownMenuItem
                  variant="destructive"
                  onClick={() => actions.deleteComment(comment.id)}
                >
                  {t("comment.delete")}
                </DropdownMenuItem>
              </DropdownMenuContent>
            </DropdownMenu>
          )}
        </div>
      </header>
      <div className="mt-1.5">
        {editing ? (
          <CommentComposer
            autoFocus
            placeholder={t("comment.edit")}
            initial={comment.lines}
            busy={false}
            onSend={(lines) => actions.editComment(comment.id, lines).then(() => setEditing(false))}
            onCancel={() => setEditing(false)}
            onFiles={actions.attach}
          />
        ) : (
          <>
            <RichTextEditor
              editable={false}
              content={comment.lines}
              revision={JSON.stringify(comment.lines)}
            />
            <LinkPreviews lines={comment.lines} />
          </>
        )}
      </div>
      {comment.reactions.length > 0 && (
        <div className="mt-2">
          <Reactions
            reactions={comment.reactions}
            onToggle={(emoji) => actions.react(emoji, comment.id)}
          />
        </div>
      )}
    </div>
  );
}
