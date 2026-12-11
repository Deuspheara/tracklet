/**
 * Following issues (TRK-194): your own choice, kept by the server for you alone so that every
 * browser and the desktop agree. `true` follows; `false` mutes an issue you would follow anyway
 * (made, assigned). Assignments and mentions reach you either way.
 */

import { toast } from "sonner";
import { put, useWrite } from "@/api/records";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";

/** The most writes the server takes at once. */
const AT_ONCE = 200;

/** Follow or stop following `issues`; resolves once the server has it. */
export function useSetSubscription() {
  const { me } = useWorkspace();
  const { write } = useWrite();
  return async (issues: { id: string; identifier: string }[], subscribed: boolean) => {
    const updated_at = Date.now();
    for (let at = 0; at < issues.length; at += AT_ONCE) {
      await write(
        ...issues
          .slice(at, at + AT_ONCE)
          .map((i) =>
            put("issue_subscription", { user_id: me, issue_id: i.id, subscribed, updated_at }),
          ),
      );
    }
    toast(subscriptionToast(issues, subscribed));
  };
}

export function subscriptionToast(issues: { identifier: string }[], subscribed: boolean): string {
  const what =
    issues.length === 1
      ? (issues[0]?.identifier ?? "")
      : t("cmd.issueCount", { count: issues.length });
  return t(subscribed ? "subscribe.on" : "subscribe.off", { what });
}
