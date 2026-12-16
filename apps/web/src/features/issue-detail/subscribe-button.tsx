/** The button of an issue's page: follow it, or stop (TRK-194). */

import { useState } from "react";
import type { IssueDetail } from "@/api/generated";
import { useSetSubscription } from "@/features/issues/subscription";
import { t } from "@/i18n";

export function SubscribeButton({ detail }: { detail: IssueDetail }) {
  const set = useSetSubscription();
  const said = detail.subscription.subscribed;
  // Shown at once; the page's next read confirms it, or puts it back when refused.
  const [chosen, setChosen] = useState<{ was: boolean; on: boolean } | null>(null);
  const on = chosen && chosen.was === said ? chosen.on : said;
  return (
    <button
      type="button"
      aria-pressed={on}
      className="rounded-md px-2 py-1 text-fg-tertiary hover:bg-popover-hover hover:text-fg"
      onClick={() => {
        setChosen({ was: said, on: !on });
        set([detail.issue], !on).catch(() => setChosen(null));
      }}
    >
      {on ? t("issue.unsubscribe") : t("issue.subscribe")}
    </button>
  );
}
