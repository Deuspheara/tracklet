/** What a notification says under its title. Pure. */

import { t } from "@/i18n";

/** By `InboxItem.kind`. */
const SAID: Record<number, (who: string) => string> = {
  0: (who) => t("inbox.said.assigned", { who }),
  1: (who) => t("inbox.said.mentioned", { who }),
  2: (who) => t("inbox.said.status", { who }),
  3: (who) => t("inbox.said.commented", { who }),
  4: () => t("inbox.said.reminder"),
  6: (who) => t("inbox.said.reacted", { who }),
  7: (who) => t("inbox.said.document", { who }),
};

export const describeNotification = (kind: number, who: string) =>
  SAID[kind]?.(who) ?? t("inbox.said.updated", { who });
