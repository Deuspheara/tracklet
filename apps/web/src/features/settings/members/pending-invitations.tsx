import { useQuery } from "@tanstack/react-query";
import { z } from "zod";
import { core } from "@/api/core";
import { copyText } from "@/components/tracklet/form";
import { List, Row, Section } from "@/components/tracklet/page";
import { Button } from "@/components/ui/button";
import { useWorkspace } from "@/features/workspace/context";
import { formatDate } from "@/lib/dates";
import { ROLES } from "@/lib/roles";
import { adminQueries, done, useAdminAction } from "../admin-api";
import { inviteLink } from "./invite-link";

export function PendingInvitations() {
  const { id: ws } = useWorkspace();
  const query = useQuery(adminQueries.invitations(ws));
  const revoke = useAdminAction(ws, (id: string) =>
    done("DELETE", `/workspaces/${ws}/invitations/${id}`),
  );
  const link = useAdminAction(ws, (id: string) =>
    core("POST", `/workspaces/${ws}/invitations/${id}/link`, z.object({ token: z.string() })),
  );
  const pending = query.data?.invitations ?? [];
  return (
    <Section title="Pending invitations">
      <List empty={query.isPending ? "Loading..." : "No invitation is waiting"}>
        {pending.map((i) => (
          <Row key={i.id}>
            <div className="mr-auto min-w-0">
              <p className="truncate font-medium text-fg">{i.email}</p>
              <p className="text-xs text-fg-tertiary">
                {ROLES[i.role]} · expires {formatDate(i.expires_at)}
                {i.invited_by && ` · invited by ${i.invited_by}`}
              </p>
            </div>
            <Button
              variant="outline"
              size="sm"
              onClick={() =>
                link.mutate(i.id, {
                  onSuccess: ({ token }) => copyText(inviteLink(token), "New link copied"),
                })
              }
            >
              Copy new link
            </Button>
            <Button variant="ghost" size="sm" onClick={() => revoke.mutate(i.id)}>
              Revoke
            </Button>
          </Row>
        ))}
      </List>
    </Section>
  );
}
