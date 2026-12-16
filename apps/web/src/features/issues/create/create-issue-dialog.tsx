/** The new-issue dialog, opened from anywhere in the shell. Its form loads when first used. */

import { type ComponentProps, Suspense, useState } from "react";
import { LoadBoundary } from "@/components/tracklet/load-boundary";
import { Dialog, DialogContent, DialogTitle } from "@/components/ui/dialog";
import { Skeleton } from "@/components/ui/skeleton";
import type { IssueDraft } from "@/features/shell/shell-state";
import { t } from "@/i18n";
import { preloadable } from "@/lib/preloadable";
import { useLast } from "@/lib/use-last";
import type { NewIssueFields as Fields } from "./new-issue-fields";

type FieldsProps = ComponentProps<typeof Fields>;

const fields = preloadable<FieldsProps>(() =>
  import("./new-issue-fields").then((m) => m.NewIssueFields),
);

export function CreateIssueDialog({
  draft,
  onClose,
}: {
  /** `null` while closed. */
  draft: IssueDraft | null;
  onClose: () => void;
}) {
  const [attempt, setAttempt] = useState(0);
  // Fetched ahead: the dialog then opens at its full height instead of growing once the form lands.
  fields.usePreload();
  const shown = useLast(draft);
  const NewIssueFields = fields.useComponent(attempt, shown);
  return (
    <Dialog open={draft !== null} onOpenChange={(open) => !open && onClose()}>
      <DialogContent
        showCloseButton={false}
        className="top-[12vh] max-h-[76vh] translate-y-0 gap-0 overflow-y-auto p-0 sm:max-w-(--size-modal-w)"
      >
        {shown && (
          <LoadBoundary onRetry={() => setAttempt((n) => n + 1)}>
            <Suspense
              fallback={
                <div className="p-5">
                  <DialogTitle className="sr-only">{t("new.title")}</DialogTitle>
                  <Skeleton className="h-40 w-full" />
                </div>
              }
            >
              <NewIssueFields draft={shown} onClose={onClose} />
            </Suspense>
          </LoadBoundary>
        )}
      </DialogContent>
    </Dialog>
  );
}
