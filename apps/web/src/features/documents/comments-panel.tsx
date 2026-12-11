/** Comments on passages of a document: each thread quotes the words it is about. */

import { useState } from "react";
import { insert, remove, update, useRecords, useWrite } from "@/api/records";
import type { DocumentCommentRecord, DocumentRecord } from "@/api/records.gen";
import { Avatar } from "@/components/tracklet/avatar";
import { Button } from "@/components/ui/button";
import { Textarea } from "@/components/ui/textarea";
import { useWorkspace } from "@/features/workspace/context";
import { userName } from "@/features/workspace/lookups";
import { t } from "@/i18n";
import { ago } from "@/lib/dates";

export interface Passage {
  quote: string;
  offset: number;
}

export function CommentsPanel({
  document,
  passage,
  onDone,
}: {
  document: DocumentRecord;
  /** The words a new comment would be about. */
  passage: Passage | null;
  onDone: () => void;
}) {
  const rows = useRecords("document_comment", { field: "document_id", value: document.id });
  const { send } = useWrite();
  const [settled, setSettled] = useState(false);
  const all = [...(rows.data ?? [])].sort((a, b) => a.created_at - b.created_at);
  const threads = all.filter((c) => c.parent_id === null);
  const resolved = threads.filter((c) => c.resolved_at !== null).length;
  const say = (body: string, about: Passage, parent_id: string | null) =>
    send(
      insert("document_comment", {
        document_id: document.id,
        // A comment is seen by those who see the document.
        team_id: document.team_id,
        parent_id,
        body,
        ...about,
      }),
    );

  return (
    <div className="flex flex-col gap-3 p-4">
      <div className="flex items-center justify-between">
        <h2 className="text-xs font-medium text-fg-tertiary">{t("documents.comments")}</h2>
        {resolved > 0 && (
          <button
            type="button"
            className="text-xs text-fg-tertiary hover:text-fg"
            onClick={() => setSettled(!settled)}
          >
            {settled
              ? t("documents.hideResolved")
              : t("documents.showResolved", { count: resolved })}
          </button>
        )}
      </div>
      {passage ? (
        <div className="rounded-lg border border-strong p-2">
          <Quote>{passage.quote}</Quote>
          <Reply
            autoFocus
            label={t("documents.passageComment")}
            placeholder={t("documents.passageCommentHint")}
            onSend={(body) => {
              say(body, passage, null);
              onDone();
            }}
            onCancel={onDone}
          />
        </div>
      ) : (
        threads.length === 0 && <p className="text-fg-tertiary">{t("documents.selectToComment")}</p>
      )}
      {threads
        .filter((t) => settled || t.resolved_at === null)
        .map((thread) => (
          <article
            key={thread.id}
            className="flex flex-col gap-2 rounded-lg border border-subtle bg-raised p-3"
          >
            <Quote>{thread.quote}</Quote>
            {[thread, ...all.filter((c) => c.parent_id === thread.id)].map((c) => (
              <Comment key={c.id} comment={c} />
            ))}
            <div className="flex items-center gap-2">
              <button
                type="button"
                className="text-xs text-fg-tertiary hover:text-fg"
                onClick={() =>
                  send(
                    update("document_comment", thread.id, {
                      resolved_at: thread.resolved_at === null ? Date.now() : null,
                    }),
                  )
                }
              >
                {thread.resolved_at === null ? t("documents.resolve") : t("documents.reopen")}
              </button>
            </div>
            <Reply
              label={t("comment.reply")}
              placeholder={t("documents.replyHint")}
              onSend={(body) => say(body, { quote: "", offset: thread.offset }, thread.id)}
            />
          </article>
        ))}
    </div>
  );
}

function Quote({ children }: { children: string }) {
  return (
    <blockquote className="line-clamp-3 border-l-2 border-warn/60 pl-2 text-xs text-fg-tertiary">
      {children}
    </blockquote>
  );
}

function Comment({ comment }: { comment: DocumentCommentRecord }) {
  const { me, directory, lookups } = useWorkspace();
  const { send } = useWrite();
  const name = userName(lookups, comment.author_id);
  return (
    <div>
      <header className="flex items-center gap-2">
        <Avatar name={name} size={16} />
        <span className="font-medium text-fg">{name}</span>
        <span className="text-xs text-fg-tertiary">{ago(comment.created_at)}</span>
        {(comment.author_id === me || directory.me.role >= 2) && (
          <button
            type="button"
            aria-label={t("documents.deleteComment", { name })}
            className="ml-auto text-xs text-fg-tertiary hover:text-fg"
            onClick={() => send(remove("document_comment", comment.id))}
          >
            {t("common.delete")}
          </button>
        )}
      </header>
      <p className="mt-1 whitespace-pre-wrap">{comment.body}</p>
    </div>
  );
}

function Reply({
  label,
  placeholder,
  autoFocus,
  onSend,
  onCancel,
}: {
  label: string;
  placeholder: string;
  autoFocus?: boolean;
  onSend: (body: string) => void;
  onCancel?: () => void;
}) {
  const [body, setBody] = useState("");
  return (
    <form
      className="mt-2 flex flex-col gap-2"
      onSubmit={(e) => {
        e.preventDefault();
        if (!body.trim()) return;
        onSend(body.trim());
        setBody("");
      }}
    >
      <Textarea
        aria-label={label}
        placeholder={placeholder}
        autoFocus={autoFocus}
        className="min-h-9"
        value={body}
        onChange={(e) => setBody(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Enter" && (e.metaKey || e.ctrlKey)) e.currentTarget.form?.requestSubmit();
        }}
      />
      {(body.trim() || onCancel) && (
        <div className="flex justify-end gap-2">
          {onCancel && (
            <Button type="button" size="xs" variant="ghost" onClick={onCancel}>
              {t("common.cancel")}
            </Button>
          )}
          <Button type="submit" size="xs" disabled={!body.trim()}>
            {t("documents.send")}
          </Button>
        </div>
      )}
    </form>
  );
}
