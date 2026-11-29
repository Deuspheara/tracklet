/** The rail beside an initiative. */
import { Archive, CornerLeftUp } from "lucide-react";
import { archive, put, update, useWrite } from "@/api/records";
import { Avatar, NoAvatar } from "@/components/tracklet/avatar";
import { ColorPicker } from "@/components/tracklet/color-picker";
import { ConfirmButton, TextInput } from "@/components/tracklet/form";
import { PriorityIcon } from "@/components/tracklet/priority-icon";
import { StatusIcon } from "@/components/tracklet/status-icon";
import { Button } from "@/components/ui/button";
import { Group, Value } from "@/features/issue-detail/property-row";
import { NONE } from "@/features/issues/pickers/options";
import { Picker } from "@/features/issues/pickers/picker";
import { AssigneePicker, PriorityPicker } from "@/features/issues/pickers/property-pickers";
import { LabelsProperty } from "@/features/labels/labels-property";
import { useWorkspace } from "@/features/workspace/context";
import { dayToInput, inputToDay } from "@/lib/dates";
import { PRIORITIES } from "@/lib/priority";
import { canNest, STATUSES, statusOf } from "./model";
import type { Initiative } from "./queries";

export function InitiativeProperties({
  initiative,
  all,
  onArchived,
}: {
  initiative: Initiative;
  all: Initiative[];
  onArchived: () => void;
}) {
  const { lookups } = useWorkspace();
  const { send, write } = useWrite();
  const { id } = initiative;
  const change = (fields: Parameters<typeof update<"initiative">>[2]) =>
    send(update("initiative", id, fields));
  const plan = (fields: { parent_id?: string | null; priority?: number; label_ids?: string[] }) =>
    send(put("initiative_plan", { initiative_id: id, ...fields }));
  const status = statusOf(initiative.status);
  const owner = initiative.owner_id ? lookups.users.get(initiative.owner_id) : undefined;
  const parent = all.find((i) => i.id === initiative.parent);

  return (
    <div className="flex flex-col px-5 pt-4 pb-8">
      <div className="flex flex-col gap-1">
        <Picker
          label="Initiative status"
          placeholder="Change status..."
          options={STATUSES.map((s) => ({
            id: String(s.stored),
            label: s.label,
            icon: <StatusIcon kind={s.kind} />,
          }))}
          selected={[String(initiative.status)]}
          onSelect={(picked) => change({ status: Number(picked) })}
          trigger={
            <Value aria-label={`Status: ${status.label}`} icon={<StatusIcon kind={status.kind} />}>
              {status.label}
            </Value>
          }
        />
        <PriorityPicker
          value={initiative.priority}
          onChange={(priority) => plan({ priority })}
          trigger={
            <Value
              aria-label={`Priority: ${PRIORITIES[initiative.priority]}`}
              empty={initiative.priority === 0}
              icon={<PriorityIcon priority={initiative.priority} />}
            >
              {initiative.priority === 0 ? "Set priority" : PRIORITIES[initiative.priority]}
            </Value>
          }
        />
        <AssigneePicker
          value={initiative.owner_id}
          onChange={(owner_id) => change({ owner_id })}
          trigger={
            <Value
              aria-label={`Owner: ${owner?.name ?? "none"}`}
              empty={!owner}
              icon={owner ? <Avatar name={owner.name} size={18} /> : <NoAvatar size={16} />}
            >
              {owner?.name ?? "Set owner"}
            </Value>
          }
        />
      </div>
      <LabelsProperty value={initiative.labelIds} onChange={(label_ids) => plan({ label_ids })} />
      <Group title="Part of">
        <Picker
          label="Parent initiative"
          placeholder="Put under..."
          options={[
            { id: NONE, label: "No parent" },
            ...all.filter((i) => canNest(all, id, i.id)).map((i) => ({ id: i.id, label: i.name })),
          ]}
          selected={[initiative.parent ?? NONE]}
          onSelect={(picked) => plan({ parent_id: picked === NONE ? null : picked })}
          trigger={
            <Value
              aria-label={`Parent: ${parent?.name ?? "none"}`}
              empty={!parent}
              icon={<CornerLeftUp size={15} />}
            >
              {parent?.name ?? "Set parent"}
            </Value>
          }
        />
      </Group>
      <Group title="Target date">
        <TextInput
          type="date"
          aria-label="Target date"
          value={initiative.target_date !== null ? dayToInput(initiative.target_date) : ""}
          onChange={(e) => change({ target_date: inputToDay(e.target.value) })}
        />
      </Group>
      <Group title="Colour">
        <ColorPicker
          label="Initiative colour"
          value={initiative.color}
          onChange={(color) => change({ color })}
        />
      </Group>
      <div className="mt-6">
        <ConfirmButton
          title="Delete this initiative?"
          description="Its projects stay. The desktop app can restore it."
          confirm="Delete"
          onConfirm={() => void write(archive("initiative", id)).then(onArchived)}
          trigger={(open) => (
            <Button variant="outline" size="sm" onClick={open}>
              <Archive /> Delete initiative
            </Button>
          )}
        />
      </div>
    </div>
  );
}
