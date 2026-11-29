import { Link } from "@tanstack/react-router";
import { update, useWrite } from "@/api/records";
import { EditableText } from "@/components/tracklet/form";
import { List, Section, Setting } from "@/components/tracklet/page";
import { Button } from "@/components/ui/button";
import { useWorkspace } from "@/features/workspace/context";
import { ADMIN } from "@/lib/roles";
import { SettingsPage } from "./settings-page";

export function WorkspacePage() {
  const { id, slug, directory } = useWorkspace();
  const { send } = useWrite();
  const admin = directory.me.role >= ADMIN;
  return (
    <SettingsPage title="Workspace">
      <Section title="General">
        <List empty="">
          {[
            <Setting key="name" title="Name">
              <EditableText
                aria-label="Workspace name"
                className="w-64"
                disabled={!admin}
                value={directory.name}
                onSave={(name) => send(update("workspace", id, { name }))}
              />
            </Setting>,
            <Setting key="url" title="Address" description="Chosen when the workspace was made.">
              <span className="font-mono text-xs text-fg-secondary">
                {window.location.host}/{slug}
              </span>
            </Setting>,
          ]}
        </List>
      </Section>
      <Section title="More workspaces">
        <div>
          <Button variant="outline" render={<Link to="/new-workspace" />}>
            Create a workspace
          </Button>
        </div>
      </Section>
    </SettingsPage>
  );
}
