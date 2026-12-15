import { Trash2 } from "lucide-react";
import { useState } from "react";
import { toast } from "sonner";
import { insert, remove, update, useRecords, useWrite } from "@/api/records";
import type { LabelRecord } from "@/api/records.gen";
import { ColorPicker } from "@/components/tracklet/color-picker";
import { ConfirmButton, EditableText, Select, TextInput } from "@/components/tracklet/form";
import { IconButton } from "@/components/tracklet/icon-button";
import { List, Row, Section } from "@/components/tracklet/page";
import { Button } from "@/components/ui/button";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { COLORS } from "@/lib/palette";
import { SettingsPage } from "./settings-page";

/** Another label of that name where this one would be offered: in its team, or workspace-wide. */
function taken(labels: LabelRecord[], name: string, team: string | null, self?: string) {
  const wanted = name.trim().toLocaleLowerCase();
  return labels.some(
    (l) =>
      l.id !== self &&
      l.name.toLocaleLowerCase() === wanted &&
      (!team || !l.team_id || l.team_id === team),
  );
}

export function LabelsPage() {
  const { directory, lookups } = useWorkspace();
  const labels = useRecords("label");
  const { send } = useWrite();
  const sorted = [...(labels.data ?? [])].sort((a, b) => a.name.localeCompare(b.name));

  return (
    <SettingsPage title={t("nav.labels")} description={t("admin.labels.description")}>
      <NewLabel />
      <Section title={t("admin.labels.all")}>
        <List empty={labels.isPending ? t("common.loading") : t("admin.labels.empty")}>
          {sorted.map((label: LabelRecord) => (
            <Row key={label.id}>
              <ColorPicker
                label={t("admin.labels.colorOf", { name: label.name })}
                value={label.color}
                onChange={(color) => send(update("label", label.id, { color }))}
              />
              <EditableText
                aria-label={t("admin.labels.nameOf", { name: label.name })}
                maxLength={120}
                className="flex-1 border-transparent"
                value={label.name}
                onSave={(name) => {
                  if (taken(sorted, name, label.team_id ?? null, label.id)) {
                    toast.error(t("admin.labels.taken", { name }));
                  } else send(update("label", label.id, { name }));
                }}
              />
              <span className="w-32 truncate max-sm:w-20 text-xs text-fg-tertiary">
                {label.team_id ? lookups.teams.get(label.team_id)?.name : t("settings.workspace")}
              </span>
              <ConfirmButton
                title={t("admin.labels.delete.title", { name: label.name })}
                description={t("admin.labels.delete.description")}
                confirm={t("admin.labels.delete.confirm")}
                onConfirm={() => send(remove("label", label.id))}
                trigger={(open) => (
                  <IconButton label={t("common.deleteName", { name: label.name })} onClick={open}>
                    <Trash2 size={14} />
                  </IconButton>
                )}
              />
            </Row>
          ))}
        </List>
        {directory.teams.length === 0 && (
          <p className="text-fg-tertiary">{t("admin.labels.noTeam")}</p>
        )}
      </Section>
    </SettingsPage>
  );
}

function NewLabel() {
  const { directory } = useWorkspace();
  const { write, isPending } = useWrite();
  const [name, setName] = useState("");
  const [color, setColor] = useState<string>(COLORS[0]);
  const [team, setTeam] = useState("");
  const duplicate = taken(useRecords("label").data ?? [], name, team || null);
  return (
    <form
      className="flex flex-wrap items-center gap-2"
      onSubmit={(e) => {
        e.preventDefault();
        if (!name.trim() || duplicate) return;
        write(insert("label", { name: name.trim(), color, team_id: team || null })).then(
          () => setName(""),
          () => {},
        );
      }}
    >
      <ColorPicker label={t("admin.labels.new.color")} value={color} onChange={setColor} />
      <TextInput
        aria-label={t("admin.labels.new.name")}
        maxLength={120}
        placeholder={t("admin.labels.new.placeholder")}
        className="min-w-48 flex-1"
        value={name}
        onChange={(e) => setName(e.target.value)}
      />
      <Select
        aria-label={t("admin.labels.new.team")}
        value={team}
        onChange={(e) => setTeam(e.target.value)}
      >
        <option value="">{t("admin.wholeWorkspace")}</option>
        {directory.teams.map((each) => (
          <option key={each.id} value={each.id}>
            {each.name}
          </option>
        ))}
      </Select>
      <Button type="submit" disabled={!name.trim() || duplicate || isPending}>
        {t("admin.labels.add")}
      </Button>
      {duplicate && !isPending && (
        <p role="alert" className="w-full text-xs text-danger">
          {t("admin.labels.taken", { name: name.trim() })}
        </p>
      )}
    </form>
  );
}
