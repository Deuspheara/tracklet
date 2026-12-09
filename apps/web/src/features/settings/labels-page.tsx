import { Trash2 } from "lucide-react";
import { useState } from "react";
import { insert, remove, update, useRecords, useWrite } from "@/api/records";
import type { LabelRecord } from "@/api/records.gen";
import { ColorPicker } from "@/components/tracklet/color-picker";
import { ConfirmButton, EditableText, Select, TextInput } from "@/components/tracklet/form";
import { IconButton } from "@/components/tracklet/icon-button";
import { List, Row, Section } from "@/components/tracklet/page";
import { Button } from "@/components/ui/button";
import { useWorkspace } from "@/features/workspace/context";
import { COLORS } from "@/lib/palette";
import { SettingsPage } from "./settings-page";

export function LabelsPage() {
  const { directory, lookups } = useWorkspace();
  const labels = useRecords("label");
  const { send } = useWrite();
  const sorted = [...(labels.data ?? [])].sort((a, b) => a.name.localeCompare(b.name));

  return (
    <SettingsPage
      title="Labels"
      description="Tags for issues, of one team or of the whole workspace."
    >
      <NewLabel />
      <Section title="All labels">
        <List empty={labels.isPending ? "Loading..." : "No labels yet"}>
          {sorted.map((label: LabelRecord) => (
            <Row key={label.id}>
              <ColorPicker
                label={`Colour of ${label.name}`}
                value={label.color}
                onChange={(color) => send(update("label", label.id, { color }))}
              />
              <EditableText
                aria-label={`Name of ${label.name}`}
                className="flex-1 border-transparent"
                value={label.name}
                onSave={(name) => send(update("label", label.id, { name }))}
              />
              <span className="w-32 truncate max-sm:w-20 text-xs text-fg-tertiary">
                {label.team_id ? lookups.teams.get(label.team_id)?.name : "Workspace"}
              </span>
              <ConfirmButton
                title={`Delete the label “${label.name}”?`}
                description="It is removed from every issue that carries it."
                confirm="Delete label"
                onConfirm={() => send(remove("label", label.id))}
                trigger={(open) => (
                  <IconButton label={`Delete ${label.name}`} onClick={open}>
                    <Trash2 size={14} />
                  </IconButton>
                )}
              />
            </Row>
          ))}
        </List>
        {directory.teams.length === 0 && <p className="text-fg-tertiary">There is no team yet.</p>}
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
  return (
    <form
      className="flex flex-wrap items-center gap-2"
      onSubmit={(e) => {
        e.preventDefault();
        if (!name.trim()) return;
        write(insert("label", { name: name.trim(), color, team_id: team || null })).then(
          () => setName(""),
          () => {},
        );
      }}
    >
      <ColorPicker label="Colour of the new label" value={color} onChange={setColor} />
      <TextInput
        aria-label="Name of the new label"
        placeholder="New label name..."
        className="min-w-48 flex-1"
        value={name}
        onChange={(e) => setName(e.target.value)}
      />
      <Select
        aria-label="Team of the new label"
        value={team}
        onChange={(e) => setTeam(e.target.value)}
      >
        <option value="">Whole workspace</option>
        {directory.teams.map((t) => (
          <option key={t.id} value={t.id}>
            {t.name}
          </option>
        ))}
      </Select>
      <Button type="submit" disabled={!name.trim() || isPending}>
        Add label
      </Button>
    </form>
  );
}
