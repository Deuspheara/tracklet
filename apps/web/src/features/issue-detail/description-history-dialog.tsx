/**
 * What one stretch of edits did to the description (TRK-209): the server's hunks against the
 * version before. An admin may delete the version; the server refuses anyone else.
 */

import { useQuery } from "@tanstack/react-query";
import { cn } from "cn";
import { useState } from "react";
import type { DescriptionVersion } from "@/api/generated";
import { getDescriptionVersionOptions } from "@/api/generated/@tanstack/react-query.gen";
import { remove, useWrite } from "@/api/records";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogTitle } from "@/components/ui/dialog";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { ago } from "@/lib/dates";
import { ADMIN } from "@/lib/roles";
import { numberLines } from "./description-diff";

export function DescriptionHistoryDialog({
  issueId,
  version,
  onClose,
}: {
  issueId: string;
  version: DescriptionVersion;
  onClose: () => void;
}) {
  const { id: ws, directory } = useWorkspace();
  const query = useQuery(
    getDescriptionVersionOptions({ path: { ws, issue: issueId, version: version.id } }),
  );
  const { write, isPending } = useWrite();
  const [confirming, setConfirming] = useState(false);
  const admin = directory.me.role >= ADMIN;
  const hunks = query.data?.hunks ?? [];

  return (
    <Dialog open onOpenChange={(open) => !open && onClose()}>
      <DialogContent showCloseButton={false} className="gap-3 p-5 sm:max-w-3xl">
        <DialogTitle>{t("history.title", { number: version.number })}</DialogTitle>
        <p className="text-fg-tertiary">
          {version.author_name} · {ago(version.updated_at)} ·{" "}
          <span className="text-ok">+{version.added}</span>{" "}
          <span className="text-danger">−{version.removed}</span>
        </p>
        <section
          aria-label={t("history.changes")}
          className="max-h-[60vh] overflow-auto rounded-lg border border-subtle font-mono text-xs"
        >
          {query.isPending ? (
            <p className="p-4 font-sans text-fg-tertiary">{t("common.loading")}</p>
          ) : query.isError ? (
            <p className="p-4 font-sans text-danger">{t("history.unreadable")}</p>
          ) : hunks.length === 0 ? (
            <p className="p-4 font-sans text-fg-tertiary">{t("history.same")}</p>
          ) : (
            hunks.map((hunk) => (
              <table
                key={`${hunk.old_start}-${hunk.new_start}`}
                className="w-full border-collapse border-subtle not-first:border-t"
              >
                <tbody>
                  {numberLines(hunk).map((line, i) => (
                    <tr
                      // biome-ignore lint/suspicious/noArrayIndexKey: lines repeat; their place is who they are.
                      key={i}
                      className={cn(
                        line.change === "added" && "bg-ok/10",
                        line.change === "removed" && "bg-danger/10",
                      )}
                    >
                      <td className="w-10 select-none px-2 text-right text-fg-tertiary">
                        {line.old ?? ""}
                      </td>
                      <td className="w-10 select-none px-2 text-right text-fg-tertiary">
                        {line.new ?? ""}
                      </td>
                      <td
                        className={cn(
                          "w-4 select-none",
                          line.change === "added" && "text-ok",
                          line.change === "removed" && "text-danger",
                        )}
                        aria-label={
                          line.change === "kept" ? undefined : t(`history.${line.change}`)
                        }
                      >
                        {line.change === "added" ? "+" : line.change === "removed" ? "−" : ""}
                      </td>
                      <td className="whitespace-pre-wrap break-words pr-3 text-fg">{line.text}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            ))
          )}
        </section>
        <div className="flex items-center justify-end gap-2">
          {admin &&
            (confirming ? (
              <>
                <span className="mr-auto text-fg-secondary">{t("history.confirm")}</span>
                <Button variant="outline" onClick={() => setConfirming(false)}>
                  {t("history.keep")}
                </Button>
                <Button
                  variant="destructive"
                  disabled={isPending}
                  onClick={() =>
                    void write(remove("issue_description_version", version.id)).then(onClose)
                  }
                >
                  {t("history.deleteVersion")}
                </Button>
              </>
            ) : (
              <Button variant="ghost" className="mr-auto" onClick={() => setConfirming(true)}>
                {t("history.delete")}
              </Button>
            ))}
          {!confirming && (
            <Button variant="outline" onClick={onClose}>
              {t("common.close")}
            </Button>
          )}
        </div>
      </DialogContent>
    </Dialog>
  );
}
