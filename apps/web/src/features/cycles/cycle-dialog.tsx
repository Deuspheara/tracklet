/** Plan a cycle, or change one: a name, the day it starts and how many weeks it lasts. */

import { useState } from "react";
import type { Cycle } from "@/api/generated";
import { insert, update, useRecords, useWrite } from "@/api/records";
import { Field, Select, TextInput } from "@/components/tracklet/form";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogTitle } from "@/components/ui/dialog";
import { t } from "@/i18n";
import { dayToInput, formatDay, inputToDay, today } from "@/lib/dates";
import { endAfterEdit, overlaps, weeksOf } from "./dates";

const WEEKS = [1, 2, 3, 4, 5, 6, 7, 8];

export function CycleDialog({
  teamId,
  cycle,
  onClose,
}: {
  teamId: string;
  /** Absent to plan a new one. */
  cycle?: Cycle;
  onClose: () => void;
}) {
  const title = cycle ? t("cycles.edit") : t("cycles.new");
  return (
    <Dialog open onOpenChange={(open) => !open && onClose()}>
      <DialogContent showCloseButton={false} className="gap-3 p-5 sm:max-w-md">
        <DialogTitle>{title}</DialogTitle>
        <Form teamId={teamId} cycle={cycle} onClose={onClose} />
      </DialogContent>
    </Dialog>
  );
}

function Form({ teamId, cycle, onClose }: Parameters<typeof CycleDialog>[0]) {
  // Every cycle of the team, the archived ones too: numbers are never used twice.
  const all = useRecords("cycle", { field: "team_id", value: teamId });
  const { write, isPending } = useWrite();
  const next = Math.max(today(), ...(all.data ?? []).map((c) => c.ends_at + 1));
  const [name, setName] = useState(cycle?.name ?? "");
  const [start, setStart] = useState<string | null>(cycle ? dayToInput(cycle.starts_on) : null);
  const [weeks, setWeeks] = useState(cycle ? weeksOf(cycle) : 2);
  const shownStart = start ?? dayToInput(next);
  const starts_on = inputToDay(shownStart);
  const ends_on = starts_on === null ? null : endAfterEdit(starts_on, weeks, cycle);
  const clash =
    starts_on === null || ends_on === null
      ? undefined
      : all.data?.find(
          (c) =>
            c.id !== cycle?.id &&
            overlaps({ starts_on, ends_on }, { starts_on: c.starts_at, ends_on: c.ends_at }),
        );

  const save = () => {
    if (starts_on === null || ends_on === null || clash || !all.data) return;
    const number = cycle?.number ?? Math.max(0, ...all.data.map((c) => c.number)) + 1;
    const fields = {
      name: name.trim() || `Cycle ${number}`,
      starts_at: starts_on,
      ends_at: ends_on,
    };
    write(
      cycle
        ? update("cycle", cycle.id, fields)
        : insert("cycle", { ...fields, team_id: teamId, number }),
      // The mutation reports why; the form stays.
    ).then(onClose, () => {});
  };

  return (
    <form
      className="flex flex-col gap-3"
      onSubmit={(e) => {
        e.preventDefault();
        save();
      }}
    >
      <Field label={t("common.name")} hint={t("cycles.nameHint")}>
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
      <Field label={t("cycles.starts")}>
        {(id) => (
          <TextInput
            id={id}
            type="date"
            value={shownStart}
            onChange={(e) => setStart(e.target.value)}
          />
        )}
      </Field>
      <Field label={t("cycles.length")}>
        {(id) => (
          <Select id={id} value={weeks} onChange={(e) => setWeeks(Number(e.target.value))}>
            {WEEKS.map((n) => (
              <option key={n} value={n}>
                {t("cycles.weeks", { count: n })}
              </option>
            ))}
          </Select>
        )}
      </Field>
      {clash && (
        <p role="alert" className="text-danger">
          {t("cycles.overlaps", {
            name: clash.name,
            from: formatDay(clash.starts_at),
            to: formatDay(clash.ends_at),
          })}
        </p>
      )}
      <div className="mt-1 flex justify-end gap-2">
        <Button type="button" variant="outline" onClick={onClose}>
          {t("common.cancel")}
        </Button>
        <Button type="submit" disabled={starts_on === null || !!clash || !all.data || isPending}>
          {cycle ? t("cycles.save") : t("cycles.create")}
        </Button>
      </div>
    </form>
  );
}
