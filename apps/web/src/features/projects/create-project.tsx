/** Starting a project: its name, what it is for and the first team on it. */
import { useNavigate } from "@tanstack/react-router";
import { Plus } from "lucide-react";
import { useState } from "react";
import { insert, useWrite } from "@/api/records";
import { Field, Select, TextInput } from "@/components/tracklet/form";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogTitle } from "@/components/ui/dialog";
import { useWorkspace } from "@/features/workspace/context";
import { colorFor } from "@/lib/palette";
import { PROJECT_STATUS } from "./status";

export function CreateProject({ teamId }: { teamId?: string }) {
  const [open, setOpen] = useState(false);
  return (
    <>
      <Button size="sm" variant="outline" onClick={() => setOpen(true)}>
        <Plus /> New project
      </Button>
      <Dialog open={open} onOpenChange={setOpen}>
        <DialogContent showCloseButton={false} className="gap-3 p-5 sm:max-w-md">
          <DialogTitle>New project</DialogTitle>
          {open && <Form teamId={teamId} close={() => setOpen(false)} />}
        </DialogContent>
      </Dialog>
    </>
  );
}

function Form({ teamId, close }: { teamId?: string; close: () => void }) {
  const { slug, directory } = useWorkspace();
  const { write, isPending } = useWrite();
  const navigate = useNavigate();
  const [name, setName] = useState("");
  const [summary, setSummary] = useState("");
  const [team, setTeam] = useState(teamId ?? directory.teams[0]?.id ?? "");

  const create = async () => {
    const id = crypto.randomUUID();
    await write(
      insert(
        "project",
        {
          name: name.trim(),
          summary: summary.trim(),
          state: PROJECT_STATUS.planned.stored,
          color: colorFor(name),
        },
        id,
      ),
      insert("project_team", { project_id: id, team_id: team }),
    );
    close();
    void navigate({ to: "/$slug/project/$id/overview", params: { slug, id } });
  };

  return (
    <form
      className="flex flex-col gap-3"
      onSubmit={(e) => {
        e.preventDefault();
        // The mutation reports why; the form stays.
        create().catch(() => {});
      }}
    >
      <Field label="Name">
        {(id) => (
          <TextInput id={id} autoFocus value={name} onChange={(e) => setName(e.target.value)} />
        )}
      </Field>
      <Field label="Summary">
        {(id) => <TextInput id={id} value={summary} onChange={(e) => setSummary(e.target.value)} />}
      </Field>
      <Field label="Team">
        {(id) => (
          <Select id={id} value={team} onChange={(e) => setTeam(e.target.value)}>
            {directory.teams.map((t) => (
              <option key={t.id} value={t.id}>
                {t.name}
              </option>
            ))}
          </Select>
        )}
      </Field>
      <div className="mt-1 flex justify-end gap-2">
        <Button type="button" variant="outline" onClick={close}>
          Cancel
        </Button>
        <Button type="submit" disabled={!name.trim() || !team || isPending}>
          Create project
        </Button>
      </div>
    </form>
  );
}
