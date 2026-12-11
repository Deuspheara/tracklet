import { Kbd } from "@/components/tracklet/kbd";
import { Dialog, DialogContent, DialogTitle } from "@/components/ui/dialog";
import { t } from "@/i18n";
import { SHORTCUTS } from "./shortcuts";

export function HelpDialog({ open, onClose }: { open: boolean; onClose: () => void }) {
  return (
    <Dialog open={open} onOpenChange={(next) => !next && onClose()}>
      <DialogContent className="max-h-[80vh] gap-4 overflow-y-auto p-5 sm:max-w-2xl">
        <DialogTitle>{t("nav.shortcuts")}</DialogTitle>
        <div className="grid gap-6 sm:grid-cols-2">
          {SHORTCUTS.map(([section, keys]) => (
            <section key={section} aria-label={section}>
              <h3 className="mb-1.5 text-xs font-medium text-fg-tertiary">{section}</h3>
              <dl>
                {keys.map(([combo, what]) => (
                  <div key={what} className="flex h-7 items-center justify-between">
                    <dt className="text-fg-secondary">{what}</dt>
                    <dd className="flex gap-1">
                      {combo.map((k) => (
                        <Kbd key={k}>{k}</Kbd>
                      ))}
                    </dd>
                  </div>
                ))}
              </dl>
            </section>
          ))}
        </div>
      </DialogContent>
    </Dialog>
  );
}
