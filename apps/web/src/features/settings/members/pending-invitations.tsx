import { useQuery } from "@tanstack/react-query";
import { z } from "zod";
import { core } from "@/api/core";
import { copyText } from "@/components/tracklet/form";
import { List, Row, Section } from "@/components/tracklet/page";
import { Button } from "@/components/ui/button";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { formatDate } from "@/lib/dates";
import { adminQueries, done, useAdminAction } from "../admin-api";
import { inviteLink } from "./invite-link";
import { ROLE_NAMES } from "./role-names";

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
    <Section title={t("admin.invitations.title")}>
      <List empty={query.isPending ? t("common.loading") : t("admin.invitations.empty")}>
        {pending.map((i) => (
          <Row key={i.id}>
            <div className="mr-auto min-w-0">
              <p className="truncate font-medium text-fg">{i.email}</p>
              <p className="text-xs text-fg-tertiary">
                {t(
                  i.invited_by ? "admin.invitations.expiresInvitedBy" : "admin.invitations.expires",
                  {
                    role: ROLE_NAMES[i.role] ?? "",
                    date: formatDate(i.expires_at),
                    name: i.invited_by ?? "",
                  },
                )}
              </p>
            </div>
            <Button
              variant="outline"
              size="sm"
              onClick={() =>
                link.mutate(i.id, {
                  onSuccess: ({ token }) =>
                    copyText(inviteLink(token), t("admin.invitations.copied")),
                })
              }
            >
              {t("admin.invitations.copy")}
            </Button>
            <Button variant="ghost" size="sm" onClick={() => revoke.mutate(i.id)}>
              {t("admin.invitations.revoke")}
            </Button>
          </Row>
        ))}
      </List>
    </Section>
  );
}
