import { Link } from "@tanstack/react-router";
import { update, useWrite } from "@/api/records";
import { Avatar } from "@/components/tracklet/avatar";
import { EditableText } from "@/components/tracklet/form";
import { List, Section, Setting } from "@/components/tracklet/page";
import { Button } from "@/components/ui/button";
import { AvatarPicker } from "@/features/avatars/picker";
import { useSignOut } from "@/features/session/session";
import { useWorkspace } from "@/features/workspace/context";
import { SettingsPage } from "./settings-page";

export function ProfilePage() {
  const { lookups, me, session, slug } = useWorkspace();
  const user = lookups.users.get(me);
  const { send } = useWrite();
  const signOut = useSignOut();
  return (
    <SettingsPage title="Profile">
      <Section title="You">
        <List empty="">
          {[
            <Setting key="avatar" title="Avatar" description="Your character, face and colour.">
              {user ? <AvatarPicker user={user} /> : <Avatar name="?" size={32} />}
            </Setting>,
            <Setting key="name" title="Name" description="How others see you in this workspace.">
              <EditableText
                aria-label="Name"
                className="w-64"
                value={user?.name ?? ""}
                onSave={(name) => send(update("user", me, { name }))}
              />
            </Setting>,
            <Setting key="email" title="Email" description="You sign in with it.">
              <span className="text-fg-secondary">{session.account.email}</span>
            </Setting>,
          ]}
        </List>
      </Section>
      <Section title="This browser">
        <div>
          <Button variant="outline" onClick={() => signOut()}>
            Sign out
          </Button>
        </div>
      </Section>
      <Section
        title="Delete account"
        description="Your account, name and address go everywhere; what you wrote stays in the workspaces."
      >
        <div>
          <Button
            variant="outline"
            render={<Link to="/$slug/settings/delete-account" params={{ slug }} />}
          >
            Delete account…
          </Button>
        </div>
      </Section>
    </SettingsPage>
  );
}
