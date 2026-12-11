/**
 * Where a project or an initiative stands, said now and then by the people on it. Newest first.
 */

import { useState } from "react";
import type { Health } from "@/api/generated";
import { insert, remove, useRecords, useWrite } from "@/api/records";
import { Select } from "@/components/tracklet/form";
import { Button } from "@/components/ui/button";
import { Textarea } from "@/components/ui/textarea";
import { Section } from "@/features/issue-detail/section";
import { HEALTH, HEALTHS } from "@/features/projects/status";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { UpdateCard } from "./update-card";

/** What the updates are about. */
export type Subject = { project_id: string } | { initiative_id: string };

export function Updates({ about }: { about: Subject }) {
  const { me, directory } = useWorkspace();
  const { send, write, isPending } = useWrite();
  const project = "project_id" in about;
  const model = project ? "project_update" : "initiative_update";
  const ofProject = useRecords(
    "project_update",
    { field: "project_id", value: project ? about.project_id : "" },
    { enabled: project },
  );
  const ofInitiative = useRecords(
    "initiative_update",
    { field: "initiative_id", value: project ? "" : about.initiative_id },
    { enabled: !project },
  );
  const rows = (project ? ofProject.data : ofInitiative.data) ?? [];
  const newest = [...rows].sort((a, b) => b.created_at - a.created_at);
  const [body, setBody] = useState("");
  const [health, setHealth] = useState<Health>("on_track");
  const post = () => {
    const update = { ...about, health: HEALTH[health].stored, body: body.trim() };
    void write(insert(model, update)).then(() => setBody(""));
  };

  return (
    <Section title={t("updates.title")}>
      <form
        className="flex flex-col gap-2 px-2 py-2"
        onSubmit={(e) => {
          e.preventDefault();
          post();
        }}
      >
        <Textarea
          aria-label={t("updates.new")}
          placeholder={t("updates.hint")}
          value={body}
          onChange={(e) => setBody(e.target.value)}
        />
        <div className="flex justify-end gap-2">
          <Select
            aria-label={t("projects.health")}
            value={health}
            onChange={(e) => setHealth(e.target.value as Health)}
          >
            {HEALTHS.map((h) => (
              <option key={h} value={h}>
                {HEALTH[h].label}
              </option>
            ))}
          </Select>
          <Button type="submit" size="sm" disabled={!body.trim() || isPending}>
            {t("updates.post")}
          </Button>
        </div>
      </form>
      <ol className="flex flex-col gap-2 px-2">
        {newest.map((u) => (
          <li key={u.id}>
            <UpdateCard
              update={u}
              onDelete={
                u.author_id === me || directory.me.role >= 2
                  ? () => send(remove(model, u.id))
                  : undefined
              }
            />
          </li>
        ))}
      </ol>
    </Section>
  );
}
