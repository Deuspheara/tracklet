import { Link } from "@tanstack/react-router";
import { update, useWrite } from "@/api/records";
import { EditableText } from "@/components/tracklet/form";
import { List, Section, Setting } from "@/components/tracklet/page";
import { Button } from "@/components/ui/button";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { ADMIN } from "@/lib/roles";
import { SettingsPage } from "./settings-page";

export function WorkspacePage() {
  const { id, slug, directory } = useWorkspace();
  const { send } = useWrite();
  const admin = directory.me.role >= ADMIN;
  return (
    <SettingsPage title={t("settings.workspace")}>
      <Section title={t("admin.general")}>
        <List empty="">
          {[
            <Setting key="name" title={t("common.name")}>
              <EditableText
                aria-label={t("admin.workspace.name")}
                className="w-64"
                disabled={!admin}
                value={directory.name}
                onSave={(name) => send(update("workspace", id, { name }))}
              />
            </Setting>,
            <Setting
              key="url"
              title={t("admin.workspace.address")}
              description={t("admin.workspace.address.description")}
            >
              <span className="font-mono text-xs text-fg-secondary">
                {window.location.host}/{slug}
              </span>
            </Setting>,
          ]}
        </List>
      </Section>
      <Section title={t("admin.workspace.more")}>
        <div>
          <Button variant="outline" render={<Link to="/new-workspace" />}>
            {t("admin.workspace.create")}
          </Button>
        </div>
      </Section>
    </SettingsPage>
  );
}
