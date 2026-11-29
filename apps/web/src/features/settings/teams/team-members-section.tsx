import { X } from "lucide-react";
import type { DirectoryTeam } from "@/api/generated";
import { put, remove, useRecords, useWrite } from "@/api/records";
import { Avatar } from "@/components/tracklet/avatar";
import { Select } from "@/components/tracklet/form";
import { IconButton } from "@/components/tracklet/icon-button";
import { List, Row, Section } from "@/components/tracklet/page";
import { useWorkspace } from "@/features/workspace/context";

export function TeamMembersSection({ team, editable }: { team: DirectoryTeam; editable: boolean }) {
  const { directory, lookups } = useWorkspace();
  const memberships = useRecords("membership", { field: "team_id", value: team.id });
  const { send } = useWrite();
  const outside = directory.users.filter((u) => u.role != null && !team.member_ids.includes(u.id));

  return (
    <Section
      title="Members"
      description="They see the team's issues."
      actions={
        editable &&
        outside.length > 0 && (
          <Select
            aria-label="Add a member"
            value=""
            onChange={(e) =>
              send(put("membership", { user_id: e.target.value, team_id: team.id, role: 1 }))
            }
          >
            <option value="" disabled>
              Add a member...
            </option>
            {outside.map((u) => (
              <option key={u.id} value={u.id}>
                {u.name}
              </option>
            ))}
          </Select>
        )
      }
    >
      <List empty="No members">
        {(memberships.data ?? []).map((m) => {
          const user = lookups.users.get(m.user_id);
          return (
            <Row key={m.id}>
              <Avatar name={user?.name ?? "?"} agent={user?.is_agent} size={22} />
              <span className="font-medium text-fg">{user?.name}</span>
              <span className="text-xs text-fg-tertiary">{user?.email}</span>
              {editable && (
                <IconButton
                  label={`Remove ${user?.name} from the team`}
                  className="ml-auto"
                  onClick={() => send(remove("membership", m.id))}
                >
                  <X size={14} />
                </IconButton>
              )}
            </Row>
          );
        })}
      </List>
    </Section>
  );
}
