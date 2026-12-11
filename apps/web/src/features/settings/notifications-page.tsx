import { put, useRecords, useWrite } from "@/api/records";
import { List, Section, Setting } from "@/components/tracklet/page";
import { Switch } from "@/components/ui/switch";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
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
      title={t("settings.notifications")}
      description={t("admin.notifications.description")}
    >
      <Section title={t("profile.email")}>
        <List empty="">
          {[
            <Setting
              key="on"
              title={t("admin.notifications.email")}
              description={session.account.email}
            >
              <Switch
                aria-label={t("admin.notifications.email")}
                checked={prefs.enabled}
                disabled={rows.isPending}
                onCheckedChange={(enabled) => change({ enabled })}
              />
            </Setting>,
            <Setting
              key="digest"
              title={t("admin.notifications.digest")}
              description={t("admin.notifications.digest.description")}
            >
              <Switch
                aria-label={t("admin.notifications.digest")}
                checked={prefs.digest}
                disabled={!prefs.enabled}
                onCheckedChange={(digest) => change({ digest })}
              />
            </Setting>,
          ]}
        </List>
      </Section>
      <Section title={t("admin.notifications.what")}>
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
