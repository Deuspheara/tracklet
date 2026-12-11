import { useState } from "react";
import { t } from "@/i18n";

/** The title, edited in place. Enter or leaving saves; Escape puts the old one back. */
export function TitleField({ title, onSave }: { title: string; onSave: (title: string) => void }) {
  const [draft, setDraft] = useState<string | null>(null);
  const commit = () => {
    const next = draft?.trim();
    if (next && next !== title) onSave(next);
    setDraft(null);
  };
  return (
    <textarea
      aria-label={t("issue.title")}
      rows={1}
      value={draft ?? title}
      onChange={(e) => setDraft(e.target.value.replace(/\n/g, " "))}
      onBlur={commit}
      onKeyDown={(e) => {
        if (e.key === "Enter") {
          e.preventDefault();
          e.currentTarget.blur();
        } else if (e.key === "Escape") {
          setDraft(null);
          // After the old title is back, so that leaving saves nothing.
          const field = e.currentTarget;
          requestAnimationFrame(() => field.blur());
        }
      }}
      className="field-sizing-content w-full resize-none bg-transparent text-heading font-semibold text-fg outline-none"
    />
  );
}
