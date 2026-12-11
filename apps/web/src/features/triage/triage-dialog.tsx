/** Confirm a verdict, saying why if there is something to say. */

import { useState } from "react";
import type { Line } from "@/api/generated";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogTitle } from "@/components/ui/dialog";
import { Textarea } from "@/components/ui/textarea";
import { plainLines } from "@/features/editor/document";
import { t } from "@/i18n";

export function TriageDialog({
  title,
  confirm,
  onConfirm,
  onClose,
}: {
  title: string;
  confirm: string;
  onConfirm: (comment: Line[]) => void;
  onClose: () => void;
}) {
  const [comment, setComment] = useState("");
  const send = () => {
    onConfirm(plainLines(comment));
    onClose();
  };
  return (
    <Dialog open onOpenChange={(open) => !open && onClose()}>
      <DialogContent showCloseButton={false} className="gap-3 p-5 sm:max-w-md">
        <DialogTitle>{title}</DialogTitle>
        <Textarea
          autoFocus
          aria-label={t("triage.comment")}
          placeholder={t("triage.commentHint")}
          value={comment}
          onChange={(e) => setComment(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter" && (e.metaKey || e.ctrlKey)) send();
          }}
        />
        <div className="flex justify-end gap-2">
          <Button variant="outline" onClick={onClose}>
            {t("common.cancel")}
          </Button>
          <Button onClick={send}>{confirm}</Button>
        </div>
      </DialogContent>
    </Dialog>
  );
}
