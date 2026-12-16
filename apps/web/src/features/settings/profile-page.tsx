import { Link } from "@tanstack/react-router";
import { update, useWrite } from "@/api/records";
import { Avatar } from "@/components/tracklet/avatar";
import { EditableText } from "@/components/tracklet/form";
import { List, Section, Setting } from "@/components/tracklet/page";
import { Button, buttonVariants } from "@/components/ui/button";
import { AvatarPicker } from "@/features/avatars/picker";
import { PasskeySection } from "@/features/passkeys/passkey-section";
import { useSignOut } from "@/features/session/session";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { SettingsPage } from "./settings-page";

export function ProfilePage() {
  const { lookups, me, session, slug } = useWorkspace();
  const user = lookups.users.get(me);
  const { send } = useWrite();
  const signOut = useSignOut();
  return (
    <SettingsPage title={t("settings.profile")}>
      <Section title={t("profile.you")}>
        <List empty="">
          {[
            <Setting
              key="avatar"
              title={t("profile.avatar")}
              description={t("profile.avatar.description")}
            >
              {user ? <AvatarPicker user={user} /> : <Avatar name="?" size={32} />}
            </Setting>,
            <Setting
              key="name"
              title={t("profile.name")}
              description={t("profile.name.description")}
            >
              <EditableText
                aria-label={t("profile.name")}
                maxLength={120}
                className="w-64"
                value={user?.name ?? ""}
                onSave={(name) => send(update("user", me, { name }))}
              />
            </Setting>,
            <Setting
              key="email"
              title={t("profile.email")}
              description={t("profile.email.description")}
            >
              <span className="text-fg-secondary">{session.account.email}</span>
            </Setting>,
          ]}
        </List>
      </Section>
      <PasskeySection />
      <Section title={t("profile.browser")}>
        <div>
          <Button variant="outline" onClick={() => signOut()}>
            {t("session.signOut")}
          </Button>
        </div>
      </Section>
      <Section title={t("profile.delete")} description={t("profile.delete.description")}>
        <div>
          <Link
            to="/$slug/settings/delete-account"
            params={{ slug }}
            className={buttonVariants({ variant: "outline" })}
          >
            {t("profile.delete.action")}
          </Link>
        </div>
      </Section>
    </SettingsPage>
  );
}
