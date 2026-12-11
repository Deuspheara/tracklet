/**
 * The Slack part of the Notifications page (ADR 0032): link your own Slack account by signing in
 * to Slack, then choose which of your notifications Slack sends you. Shown once Slack is connected
 * to the workspace.
 */

import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { errorMessage } from "@/api/errors";
import {
  getPushPreferencesOptions,
  getPushPreferencesQueryKey,
  removeChatLinkMutation,
  setPushPreferencesMutation,
  startChatLinkMutation,
} from "@/api/generated/@tanstack/react-query.gen";
import { List, Section, Setting } from "@/components/tracklet/page";
import { Button } from "@/components/ui/button";
import { Switch } from "@/components/ui/switch";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { EMAIL_KINDS, hasKind, toggleKind } from "./email-kinds";

/** Every kind listed here; what the server calls "all" is wider than a number here can hold. */
const LISTED = EMAIL_KINDS.reduce((all, k) => all | (1 << k.kind), 0);

/** The kinds as a small mask: "all" (the server's default) reads as every listed kind. */
export const slackKinds = (kinds: number) => (kinds < 0 || kinds > 0xffff ? LISTED : kinds);

/** What Slack sent the browser back with, after linking. */
function outcome(): string | null {
  const q = new URLSearchParams(window.location.search);
  const linked = q.get("slack_linked");
  if (linked) return t("admin.slack.linkedTo", { name: linked });
  return q.get("slack_problem");
}

export function SlackSection() {
  const { id: ws } = useWorkspace();
  const client = useQueryClient();
  const options = { path: { ws } };
  const prefs = useQuery(getPushPreferencesOptions(options));
  const refresh = () => client.invalidateQueries({ queryKey: getPushPreferencesQueryKey(options) });
  const start = useMutation({
    ...startChatLinkMutation(),
    onSuccess: (answer) => {
      window.location.assign(answer.url);
    },
  });
  const unlink = useMutation({ ...removeChatLinkMutation(), onSuccess: refresh });
  const save = useMutation({ ...setPushPreferencesMutation(), onSuccess: refresh });
  const slack = prefs.data?.chat?.find((c) => c.provider === "slack");
  if (!prefs.data || !slack?.available) return null;
  const kinds = slackKinds(slack.kinds);
  const said = outcome();
  const failure = start.error ?? unlink.error ?? save.error;
  const change = (next: number) =>
    save.mutate({
      path: { ws },
      body: {
        // Pushes stay as they are; "all" goes back as every bit (-1), which a number here holds.
        kinds: prefs.data.kinds > Number.MAX_SAFE_INTEGER ? -1 : prefs.data.kinds,
        chat: [{ provider: "slack", kinds: next }],
      },
    });
  return (
    <Section
      title="Slack"
      description={failure ? errorMessage(failure) : (said ?? t("admin.slack.description"))}
    >
      <List empty="">
        {[
          <Setting
            key="account"
            title={(slack.linked && slack.account) || t("admin.slack.account")}
            description={t(slack.linked ? "admin.slack.linked" : "admin.slack.notLinked")}
          >
            {slack.linked ? (
              <Button
                variant="outline"
                size="sm"
                disabled={unlink.isPending}
                onClick={() => unlink.mutate({ path: { ws, provider: "slack" } })}
              >
                {t("admin.slack.unlink")}
              </Button>
            ) : (
              <Button
                size="sm"
                disabled={start.isPending}
                onClick={() => start.mutate({ path: { ws, provider: "slack" } })}
              >
                {t("admin.slack.link")}
              </Button>
            )}
          </Setting>,
          ...(slack.linked
            ? EMAIL_KINDS.map((k) => (
                <Setting key={k.kind} title={k.title} description={k.description}>
                  <Switch
                    aria-label={t("admin.slack.kind", { kind: k.title })}
                    checked={hasKind(kinds, k.kind)}
                    disabled={save.isPending}
                    onCheckedChange={() => change(toggleKind(kinds, k.kind))}
                  />
                </Setting>
              ))
            : []),
        ]}
      </List>
    </Section>
  );
}
