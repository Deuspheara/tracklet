/**
 * A team plan whose payment failed, for the workspace's admins: the way to put it right.
 * `running`: its seats still count while the payment is tried again.
 */
import { useMutation } from "@tanstack/react-query";
import { TriangleAlert } from "lucide-react";
import { billingTeamPortalMutation } from "@/api/generated/@tanstack/react-query.gen";
import { List, Row, Section } from "@/components/tracklet/page";
import { Button } from "@/components/ui/button";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { refusal } from "./account";

export function TeamUnpaid({ running }: { running: boolean }) {
  const { id } = useWorkspace();
  const portal = useMutation({
    ...billingTeamPortalMutation(),
    meta: { quiet: true },
    onSuccess: ({ url }) => window.location.assign(url),
  });
  return (
    <Section title={t("billing.team.title")}>
      <List empty="">
        {[
          <Row key="failed" className="justify-between">
            <div className="min-w-0 flex-1 basis-64">
              {/* The mark is red, the words are not: red text is too faint in the light theme. */}
              <p className="flex items-center gap-1.5 font-medium text-fg">
                <TriangleAlert size={15} aria-hidden className="shrink-0 text-danger" />
                {t("billing.team.failed")}
              </p>
              <p className="text-xs text-fg-tertiary">
                {t(running ? "billing.team.failed.running" : "billing.team.failed.text")}
              </p>
            </div>
            <Button
              disabled={portal.isPending || portal.isSuccess}
              onClick={() => portal.mutate({ path: { workspace_id: id } })}
            >
              {t("billing.team.failed.manage")}
            </Button>
          </Row>,
        ]}
      </List>
      {portal.error && (
        <p role="alert" className="text-danger">
          {refusal(portal.error, "portal")}
        </p>
      )}
    </Section>
  );
}
