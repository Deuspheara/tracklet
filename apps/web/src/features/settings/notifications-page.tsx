import { put, useRecords, useWrite } from "@/api/records";
import { List, Section, Setting } from "@/components/tracklet/page";
import { Switch } from "@/components/ui/switch";
import { useWorkspace } from "@/features/workspace/context";
import { DEFAULT_KINDS, EMAIL_KINDS, hasKind, toggleKind } from "./email-kinds";
import { SettingsPage } from "./settings-page";
import { SlackSection } from "./slack-section";

export function NotificationsPage() {
  const { me, session } = useWorkspace();
  const rows = useRecords("email_prefs", { field: "user_id", value: me });
  const { send } = useWrite();
  const saved = rows.data?.[0];
  const prefs = {
    enabled: saved?.enabled ?? false,
    digest: saved?.digest ?? false,
    kinds: saved?.kinds ?? DEFAULT_KINDS,
  };
  const change = (next: Partial<typeof prefs>) =>
    send(put("email_prefs", { user_id: me, ...prefs, ...next }));

  return (
    <SettingsPage
      title="Notifications"
      description="Everything arrives in your inbox. Choose what is also mailed to you."
    >
      <Section title="Email">
        <List empty="">
          {[
            <Setting key="on" title="Email notifications" description={session.account.email}>
              <Switch
                aria-label="Email notifications"
                checked={prefs.enabled}
                disabled={rows.isPending}
                onCheckedChange={(enabled) => change({ enabled })}
              />
            </Setting>,
            <Setting
              key="digest"
              title="Gather into digests"
              description="Fewer mails, sent after a while; the less urgent wait longer."
            >
              <Switch
                aria-label="Gather into digests"
                checked={prefs.digest}
                disabled={!prefs.enabled}
                onCheckedChange={(digest) => change({ digest })}
              />
            </Setting>,
          ]}
        </List>
      </Section>
      <Section title="What to mail">
        <List empty="">
          {EMAIL_KINDS.map((k) => (
            <Setting key={k.kind} title={k.title} description={k.description}>
              <Switch
                aria-label={k.title}
                checked={hasKind(prefs.kinds, k.kind)}
                disabled={!prefs.enabled}
                onCheckedChange={() => change({ kinds: toggleKind(prefs.kinds, k.kind) })}
              />
            </Setting>
          ))}
        </List>
      </Section>
      <SlackSection />
    </SettingsPage>
  );
}
