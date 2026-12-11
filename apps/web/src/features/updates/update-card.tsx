import type { ReactNode } from "react";
import { Avatar } from "@/components/tracklet/avatar";
import { HealthLabel } from "@/features/projects/health-label";
import { healthOf } from "@/features/projects/status";
import { useWorkspace } from "@/features/workspace/context";
import { userName } from "@/features/workspace/lookups";
import { t } from "@/i18n";
import { ago } from "@/lib/dates";

export function UpdateCard({
  update,
  subject,
  onDelete,
}: {
  update: { author_id: string; health: number; body: string; created_at: number };
  /** What it is about, where the page does not already say so. */
  subject?: ReactNode;
  onDelete?: () => void;
}) {
  const { lookups } = useWorkspace();
  const name = userName(lookups, update.author_id);
  return (
    <article className="rounded-lg border border-subtle bg-raised px-4 py-3">
      {subject && <div className="mb-1.5">{subject}</div>}
      <header className="flex items-center gap-2">
        <Avatar name={name} />
        <span className="font-medium text-fg">{name}</span>
        <HealthLabel health={healthOf(update.health)} />
        <span className="text-xs text-fg-tertiary">{ago(update.created_at)}</span>
        {onDelete && (
          <button
            type="button"
            className="ml-auto text-xs text-fg-tertiary hover:text-fg"
            onClick={onDelete}
          >
            {t("common.delete")}
          </button>
        )}
      </header>
      <p className="mt-1.5 whitespace-pre-wrap">{update.body}</p>
    </article>
  );
}
