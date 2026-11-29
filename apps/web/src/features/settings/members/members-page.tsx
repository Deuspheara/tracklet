import { useNavigate, useSearch } from "@tanstack/react-router";
import { UserMinus } from "lucide-react";
import { useState } from "react";
import { remove, update, useRecords, useWrite } from "@/api/records";
import { Avatar } from "@/components/tracklet/avatar";
import { ConfirmButton, Select, TextInput } from "@/components/tracklet/form";
import { IconButton } from "@/components/tracklet/icon-button";
import { List, Row, Section } from "@/components/tracklet/page";
import { Button } from "@/components/ui/button";
import { useWorkspace } from "@/features/workspace/context";
import { ADMIN, OWNER, ROLES } from "@/lib/roles";
import { SettingsPage } from "../settings-page";
import { InviteDialog } from "./invite-dialog";
import { PendingInvitations } from "./pending-invitations";

export function MembersPage() {
  const { directory, me } = useWorkspace();
  const memberships = useRecords("membership", { field: "user_id", value: me });
  const all = useRecords("membership");
  const { send } = useWrite();
  const [search, setSearch] = useState("");
  // The address may ask for the dialog, as "Invite people" in the sidebar does.
  const asked = useSearch({ strict: false }) as { invite?: boolean };
  const navigate = useNavigate();
  const [writing, setWriting] = useState(false);
  const setInviting = (open: boolean) => {
    setWriting(open);
    if (!open && asked.invite) void navigate({ to: ".", search: {}, replace: true });
  };
  const admin = directory.me.role >= ADMIN;
  const owner = directory.me.role >= OWNER;
  const wanted = search.trim().toLowerCase();
  const members = directory.users.filter(
    (u) => u.role != null && `${u.name} ${u.email}`.toLowerCase().includes(wanted),
  );
  /** The workspace membership of a person: the one without a team. */
  const seat = (user: string) => (all.data ?? []).find((m) => m.user_id === user && !m.team_id);
  const everything = (user: string) => (all.data ?? []).filter((m) => m.user_id === user);

  return (
    <SettingsPage
      title="Members"
      actions={admin && <Button onClick={() => setInviting(true)}>Invite</Button>}
    >
      <TextInput
        aria-label="Search members"
        placeholder="Search by name or email"
        value={search}
        onChange={(e) => setSearch(e.target.value)}
      />
      <Section title={`Active ${members.length}`}>
        <List empty={memberships.isPending ? "Loading..." : "Nobody matches"}>
          {members.map((user) => {
            const row = seat(user.id);
            // Only owners touch owners; nobody changes their own role by accident.
            const editable =
              admin && !!row && user.id !== me && ((user.role ?? 0) < OWNER || owner);
            return (
              <Row key={user.id}>
                <Avatar name={user.name} agent={user.is_agent} size={28} />
                <div className="mr-auto min-w-0">
                  <p className="truncate font-medium text-fg">{user.name}</p>
                  <p className="truncate text-xs text-fg-tertiary">
                    {user.is_agent ? "Agent" : user.email}
                  </p>
                </div>
                {editable ? (
                  <Select
                    aria-label={`Role of ${user.name}`}
                    value={user.role ?? 0}
                    onChange={(e) =>
                      send(update("membership", row.id, { role: Number(e.target.value) }))
                    }
                  >
                    {ROLES.slice(0, owner ? OWNER + 1 : OWNER).map((name, value) => (
                      <option key={name} value={value}>
                        {name}
                      </option>
                    ))}
                  </Select>
                ) : (
                  <span className="text-fg-secondary">{ROLES[user.role ?? 0]}</span>
                )}
                {editable && (
                  <ConfirmButton
                    title={`Remove ${user.name}?`}
                    description="They lose access to this workspace. What they wrote stays."
                    confirm="Remove member"
                    onConfirm={() =>
                      send(...everything(user.id).map((m) => remove("membership", m.id)))
                    }
                    trigger={(open) => (
                      <IconButton label={`Remove ${user.name}`} onClick={open}>
                        <UserMinus size={14} />
                      </IconButton>
                    )}
                  />
                )}
              </Row>
            );
          })}
        </List>
      </Section>
      {admin && <PendingInvitations />}
      <InviteDialog open={writing || (admin && !!asked.invite)} onOpenChange={setInviting} />
    </SettingsPage>
  );
}
