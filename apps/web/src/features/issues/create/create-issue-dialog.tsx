/** The new-issue dialog, opened from anywhere in the shell. Its form loads when first used. */

import { lazy, Suspense, useMemo, useState } from "react";
import { LoadBoundary } from "@/components/tracklet/load-boundary";
import { Dialog, DialogContent, DialogTitle } from "@/components/ui/dialog";
import { Skeleton } from "@/components/ui/skeleton";
import type { IssueDraft } from "@/features/shell/shell-state";
import { t } from "@/i18n";

const fetchFields = () =>
  lazy(() => import("./new-issue-fields").then((m) => ({ default: m.NewIssueFields })));

export function CreateIssueDialog({
  draft,
  onClose,
}: {
  /** `null` while closed. */
  draft: IssueDraft | null;
  onClose: () => void;
}) {
  const [attempt, setAttempt] = useState(0);
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new attempt is the point
  const NewIssueFields = useMemo(fetchFields, [attempt]);
  return (
    <Dialog open={draft !== null} onOpenChange={(open) => !open && onClose()}>
      <DialogContent
        showCloseButton={false}
        className="top-[12vh] max-h-[76vh] translate-y-0 gap-0 overflow-y-auto p-0 sm:max-w-(--size-modal-w)"
      >
        {draft && (
          <LoadBoundary onRetry={() => setAttempt((n) => n + 1)}>
            <Suspense
              fallback={
                <div className="p-5">
                  <DialogTitle className="sr-only">{t("new.title")}</DialogTitle>
                  <Skeleton className="h-40 w-full" />
                </div>
              }
            >
              <NewIssueFields draft={draft} onClose={onClose} />
            </Suspense>
          </LoadBoundary>
        )}
      </DialogContent>
    </Dialog>
  );
}
