/** The rail beside an initiative. */

import { Archive, CornerLeftUp } from "lucide-react";
import { archive, put, update, useWrite } from "@/api/records";
import { Avatar, NoAvatar } from "@/components/tracklet/avatar";
import { ColorPicker } from "@/components/tracklet/color-picker";
import { DateInput } from "@/components/tracklet/date-input";
import { ConfirmButton } from "@/components/tracklet/form";
import { PriorityIcon } from "@/components/tracklet/priority-icon";
import { StatusIcon } from "@/components/tracklet/status-icon";
import { Button } from "@/components/ui/button";
import { Group, Value } from "@/features/issue-detail/property-row";
import { NONE } from "@/features/issues/pickers/options";
import { Picker } from "@/features/issues/pickers/picker";
import { AssigneePicker, PriorityPicker } from "@/features/issues/pickers/property-pickers";
import { LabelsProperty } from "@/features/labels/labels-property";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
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
          label={t("initiatives.statusLabel")}
          placeholder={t("projects.changeStatus")}
          options={STATUSES.map((s) => ({
            id: String(s.stored),
            label: s.label,
            icon: <StatusIcon kind={s.kind} />,
          }))}
          selected={[String(initiative.status)]}
          onSelect={(picked) => change({ status: Number(picked) })}
          trigger={
            <Value
              aria-label={t("field.statusValue", { value: status.label })}
              icon={<StatusIcon kind={status.kind} />}
            >
              {status.label}
            </Value>
          }
        />
        <PriorityPicker
          value={initiative.priority}
          onChange={(priority) => plan({ priority })}
          trigger={
            <Value
              aria-label={t("field.priorityValue", {
                value: PRIORITIES[initiative.priority] ?? "",
              })}
              empty={initiative.priority === 0}
              icon={<PriorityIcon priority={initiative.priority} />}
            >
              {initiative.priority === 0 ? t("field.setPriority") : PRIORITIES[initiative.priority]}
            </Value>
          }
        />
        <AssigneePicker
          value={initiative.owner_id}
          onChange={(owner_id) => change({ owner_id })}
          trigger={
            <Value
              aria-label={t("initiatives.ownerValue", { name: owner?.name ?? t("common.none") })}
              empty={!owner}
              icon={owner ? <Avatar name={owner.name} size={18} /> : <NoAvatar size={16} />}
            >
              {owner?.name ?? t("initiatives.setOwner")}
            </Value>
          }
        />
      </div>
      <LabelsProperty value={initiative.labelIds} onChange={(label_ids) => plan({ label_ids })} />
      <Group title={t("initiatives.partOf")}>
        <Picker
          label={t("initiatives.parent")}
          placeholder={t("initiatives.putUnder")}
          options={[
            { id: NONE, label: t("group.noParent") },
            ...all.filter((i) => canNest(all, id, i.id)).map((i) => ({ id: i.id, label: i.name })),
          ]}
          selected={[initiative.parent ?? NONE]}
          onSelect={(picked) => plan({ parent_id: picked === NONE ? null : picked })}
          trigger={
            <Value
              aria-label={t("initiatives.parentValue", { name: parent?.name ?? t("common.none") })}
              empty={!parent}
              icon={<CornerLeftUp size={15} />}
            >
              {parent?.name ?? t("issue.setParent")}
            </Value>
          }
        />
      </Group>
      <Group title={t("projects.targetDate")}>
        <DateInput
          aria-label={t("projects.targetDate")}
          value={initiative.target_date}
          onSave={(target_date) => change({ target_date })}
        />
      </Group>
      <Group title={t("initiatives.colour")}>
        <ColorPicker
          label={t("initiatives.colourLabel")}
          value={initiative.color}
          onChange={(color) => change({ color })}
        />
      </Group>
      <div className="mt-6">
        <ConfirmButton
          title={t("initiatives.deleteTitle")}
          description={t("initiatives.deleteNote")}
          confirm={t("common.delete")}
          onConfirm={() => void write(archive("initiative", id)).then(onArchived)}
          trigger={(open) => (
            <Button variant="outline" size="sm" onClick={open}>
              <Archive /> {t("initiatives.delete")}
            </Button>
          )}
        />
      </div>
    </div>
  );
}
