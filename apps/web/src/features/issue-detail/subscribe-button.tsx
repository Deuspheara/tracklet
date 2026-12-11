/** The bell of an issue's page: follow it, or stop (TRK-194). */

import { Bell, BellRing } from "lucide-react";
import { useState } from "react";
import type { IssueDetail } from "@/api/generated";
import { IconButton } from "@/components/tracklet/icon-button";
import { useSetSubscription } from "@/features/issues/subscription";
import { t } from "@/i18n";

export function SubscribeButton({ detail }: { detail: IssueDetail }) {
  const set = useSetSubscription();
  const said = detail.subscription.subscribed;
  // Shown at once; the page's next read confirms it, or puts it back when refused.
  const [chosen, setChosen] = useState<{ was: boolean; on: boolean } | null>(null);
  const on = chosen && chosen.was === said ? chosen.on : said;
  return (
    <IconButton
      label={on ? t("issue.unsubscribe") : t("issue.subscribe")}
      aria-pressed={on}
      onClick={() => {
        setChosen({ was: said, on: !on });
        set([detail.issue], !on).catch(() => setChosen(null));
      }}
    >
      {on ? <BellRing size={15} className="text-brand" /> : <Bell size={15} />}
    </IconButton>
  );
}
