/** Writes of the issue page whose answer is the whole issue. */

import { useMutation, useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { toast } from "sonner";
import type { IssueDetail, Line, RelationKind } from "@/api/generated";
import {
  addCommentMutation,
  addRelationMutation,
  deleteCommentMutation,
  duplicateIssueMutation,
  editCommentMutation,
  getIssueQueryKey,
  placeSubIssueMutation,
  removeRelationMutation,
  restoreIssueMutation,
  toggleReactionMutation,
  trashIssueMutation,
} from "@/api/generated/@tanstack/react-query.gen";
import { archive as archiveRow, useWrite } from "@/api/records";
import { useUpload } from "@/features/files/upload";
import { record } from "@/features/undo/store";
import { useUndo } from "@/features/undo/use-undo";
import { useWorkspace } from "@/features/workspace/context";
import { invalidate } from "@/features/workspace/live";
import { t } from "@/i18n";

/** `issue` is the identifier the page was opened with, which names its cached query. */
export function useIssueActions(issue: string, issueId: string) {
  const { upload } = useUpload(issueId);
  const { write } = useWrite();
  const { id: ws, slug } = useWorkspace();
  const client = useQueryClient();
  const navigate = useNavigate();
  const path = { ws, issue };
  const show = (detail: IssueDetail) => client.setQueryData(getIssueQueryKey({ path }), detail);

  const comment = useMutation({ ...addCommentMutation(), onSuccess: show });
  const uncomment = useMutation({ ...deleteCommentMutation(), onSuccess: show });
  const react = useMutation({ ...toggleReactionMutation(), onSuccess: show });
  const rewrite = useMutation({ ...editCommentMutation(), onSuccess: show });
  // A relation changes the other issue too, and may close this one.
  const related = (detail: IssueDetail) => {
    show(detail);
    void invalidate(client, ws, new Set(["listIssues", "getIssue"]));
  };
  const relate = useMutation({ ...addRelationMutation(), onSuccess: related });
  const unrelate = useMutation({ ...removeRelationMutation(), onSuccess: related });
  const place = useMutation({
    ...placeSubIssueMutation(),
    onSuccess: (detail) => {
      show(detail);
      void invalidate(client, ws, new Set(["listIssues"]));
    },
  });
  const copy = useMutation({
    ...duplicateIssueMutation(),
    onSuccess: (made) => {
      void invalidate(client, ws, new Set(["listIssues", "listProjects"]));
      toast.success(t("toast.duplicated", { identifier: made.identifier }));
      void navigate({
        to: "/$slug/issue/$identifier",
        params: { slug, identifier: made.identifier },
      });
    },
  });
  const restore = useMutation({
    ...restoreIssueMutation(),
    onSuccess: (detail) => {
      show(detail);
      void invalidate(client, ws, new Set(["listIssues"]));
    },
  });
  const { revert } = useUndo();
  const trash = useMutation({
    ...trashIssueMutation(),
    onSuccess: (detail) => {
      show(detail);
      void invalidate(client, ws, new Set(["listIssues"]));
      const what = detail.issue.identifier;
      const step = record(ws, { kind: "trash", what, ids: [issueId] });
      toast(t("toast.deleted", { what }), {
        action: { label: t("common.undo"), onClick: () => revert(step) },
      });
      void navigate({ to: "/$slug/my-issues", params: { slug } });
    },
  });

  return {
    attach: upload,
    comment: (lines: Line[], parent?: string) =>
      comment.mutateAsync({ path, body: { lines, parent_id: parent } }),
    commenting: comment.isPending,
    deleteComment: (id: string) => uncomment.mutate({ path: { ...path, comment: id } }),
    editComment: (id: string, lines: Line[]) =>
      rewrite.mutateAsync({ path: { ...path, comment: id }, body: { lines } }),
    relate: (kind: RelationKind, other: string) => relate.mutate({ path, body: { kind, other } }),
    unrelate: (relation: string) => unrelate.mutate({ path: { ...path, relation } }),
    duplicate: () => copy.mutate({ path }),
    /** Move a sub-issue in front of a sibling, or last. */
    placeSubIssue: (child: string, before: string | null) =>
      place.mutate({ path: { ws, issue: child }, body: { before } }),
    react: (emoji: string, commentId?: string) =>
      react.mutate({ path, body: { emoji, comment_id: commentId } }),
    trash: () => trash.mutate({ path }),
    /** Put away without deleting: the team's archive brings it back. */
    archive: () =>
      void write(archiveRow("issue", issueId)).then(() => {
        const step = record(ws, { kind: "archive", what: issue, ids: [issueId] });
        toast.success(t("toast.issueArchived"), {
          action: { label: t("common.undo"), onClick: () => revert(step) },
        });
        void navigate({ to: "/$slug/my-issues", params: { slug } });
      }),
    restore: () => restore.mutate({ path }),
  };
}
