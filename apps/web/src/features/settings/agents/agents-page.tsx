/** Agent actions: what waits for a decision, runs, what was done (and undone), and the rules. */

import { useQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { errorMessage } from "@/api/errors";
import { List, Row, Section } from "@/components/tracklet/page";
import { Button } from "@/components/ui/button";
import { signatureWords } from "@/features/agent/signed";
import { useJournalShown } from "@/features/journal/flag";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { ago } from "@/lib/dates";
import { ADMIN } from "@/lib/roles";
import { adminQueries, done, useAdminAction } from "../admin-api";
import { SettingsPage } from "../settings-page";
import { ApprovalCard } from "./approval-card";
import { bounds } from "./limits";
import { Rules } from "./rules";
import { Runs } from "./runs";
import { type Call, callTitle, sentence, statusWord } from "./words";

export function AgentsPage() {
  const { id: ws, slug, directory } = useWorkspace();
  const journal = useJournalShown();
  const query = useQuery(adminQueries.agents(ws));
  const data = query.data;
  return (
    <SettingsPage title={t("settings.agentActions")} description={t("agentSettings.description")}>
      {query.error && (
        <p role="alert" className="text-danger">
          {errorMessage(query.error)}
        </p>
      )}
      {data && (
        <>
          <Section title={t("agentSettings.waiting")}>
            <List empty={t("agentSettings.nothingWaiting")}>
              {data.approvals.map((approval) => (
                <ApprovalCard key={approval.id} approval={approval} batch={data.settings.batch} />
              ))}
            </List>
          </Section>
          <Runs
            runs={data.runs}
            unavailable={data.runs_unavailable}
            bounds={bounds(data.settings.limits)}
          />
          <Section
            title={t("agentSettings.changes")}
            description={t("agentSettings.changes.description")}
            actions={
              journal && (
                <Link
                  to="/$slug/journal"
                  params={{ slug }}
                  search={{ who: "agents" }}
                  className="text-link underline"
                >
                  {t("journal.fromAgents")}
                </Link>
              )
            }
          >
            <List empty={t("agentSettings.nothingYet")}>
              {data.calls.map((call) => (
                <CallRow key={call.id} call={call} />
              ))}
            </List>
          </Section>
          {directory.me.role >= ADMIN && <Rules settings={data.settings} />}
        </>
      )}
    </SettingsPage>
  );
}

function CallRow({ call }: { call: Call }) {
  const { id: ws, directory } = useWorkspace();
  const undo = useAdminAction(ws, () => done("POST", `/workspaces/${ws}/ai/calls/${call.id}/undo`));
  const signed = signatureWords(call.signature);
  // The signature already says for whom.
  const who =
    !signed && call.on_behalf_of !== directory.me.user_id && call.on_behalf_name
      ? ` · ${t("agentSettings.for", { name: call.on_behalf_name })}`
      : "";
  return (
    <Row>
      <div className="mr-auto min-w-0">
        <p className="whitespace-pre-wrap break-words text-fg">{callTitle(call)}</p>
        <p className="text-xs text-fg-tertiary">
          {statusWord(call.status)} · {ago(call.created_at)}
          {who}
        </p>
        {signed && <p className="text-xs text-fg-tertiary">{signed}</p>}
        {call.problem && call.status !== "done" && (
          <p className="text-xs text-fg-tertiary">{sentence(call.problem)}</p>
        )}
        {undo.error && (
          <p role="alert" className="text-xs text-danger">
            {errorMessage(undo.error)}
          </p>
        )}
      </div>
      {call.can_undo && (
        <Button
          size="sm"
          variant="outline"
          disabled={undo.isPending}
          onClick={() => undo.mutate(undefined)}
        >
          {t("common.undo")}
        </Button>
      )}
    </Row>
  );
}
