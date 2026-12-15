/** Name a view and say who sees it. */

import { useState } from "react";
import { Field, Select, TextInput } from "@/components/tracklet/form";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogTitle } from "@/components/ui/dialog";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { SCOPES, type Scope } from "./model";

export interface ViewNaming {
  name: string;
  scope: Scope;
  teamId: string | null;
}

export function ViewDialog({
  title,
  initial,
  onSave,
  onClose,
}: {
  title: string;
  initial: ViewNaming;
  /** Resolves once saved; the dialog closes then. */
  onSave: (naming: ViewNaming) => Promise<unknown>;
  onClose: () => void;
}) {
  const { directory } = useWorkspace();
  const [name, setName] = useState(initial.name);
  const [scope, setScope] = useState(initial.scope);
  const [teamId, setTeam] = useState(initial.teamId ?? directory.teams[0]?.id ?? null);
  const [saving, setSaving] = useState(false);

  const save = () => {
    setSaving(true);
    // The mutation reports why a save failed; the form stays.
    onSave({ name: name.trim(), scope, teamId }).then(onClose, () => setSaving(false));
  };

  return (
    <Dialog open onOpenChange={(open) => !open && onClose()}>
      <DialogContent showCloseButton={false} className="gap-3 p-5 sm:max-w-md">
        <DialogTitle>{title}</DialogTitle>
        <form
          className="flex flex-col gap-3"
          onSubmit={(e) => {
            e.preventDefault();
            save();
          }}
        >
          <Field label={t("common.name")}>
            {(id) => (
              <TextInput
                id={id}
                autoFocus
                maxLength={120}
                value={name}
                onChange={(e) => setName(e.target.value)}
              />
            )}
          </Field>
          <Field label={t("views.visibleTo")}>
            {(id) => (
              <Select id={id} value={scope} onChange={(e) => setScope(e.target.value as Scope)}>
                <option value="personal">{t("views.onlyMe")}</option>
                <option value="team">{SCOPES.team}</option>
                <option value="workspace">{SCOPES.workspace}</option>
              </Select>
            )}
          </Field>
          {scope === "team" && (
            <Field label={t("views.scope.team")}>
              {(id) => (
                <Select id={id} value={teamId ?? ""} onChange={(e) => setTeam(e.target.value)}>
                  {directory.teams.map((team) => (
                    <option key={team.id} value={team.id}>
                      {team.name}
                    </option>
                  ))}
                </Select>
              )}
            </Field>
          )}
          <div className="mt-1 flex justify-end gap-2">
            <Button type="button" variant="outline" onClick={onClose}>
              {t("common.cancel")}
            </Button>
            <Button type="submit" disabled={!name.trim() || saving}>
              {t("views.save")}
            </Button>
          </div>
        </form>
      </DialogContent>
    </Dialog>
  );
}
