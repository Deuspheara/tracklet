/** One thing an agent waits to do: what exactly, why a person is asked, yes or no. */

import { useState } from "react";
import { toast } from "sonner";
import { core } from "@/api/core";
import { errorMessage, errorStatus } from "@/api/errors";
import { BeforeAfter } from "@/components/tracklet/before-after";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { decided, useAdminAction } from "../admin-api";
import { ApprovalInput, type Args, type Edits, editable, edited, fixed } from "./approval-input";
import { type Approval, batchOffer, canBatch, reason } from "./words";

type Decision = { approve: boolean; batch?: number; reason?: string; input?: Args };

/** Sends a person's yes or no, and says it when the request moved on meanwhile. */
export function useDecide(id: string, onDecided?: () => void) {
  const { id: ws } = useWorkspace();
  const decide = useAdminAction(ws, (body: Decision) =>
    core("POST", `/workspaces/${ws}/ai/approvals/${id}`, decided, body).catch((error) => {
      // Decided elsewhere: the list is out of date. The app's toast says it, as the card goes.
      if (errorStatus(error) === 404) {
        onDecided?.();
      }
      throw error;
    }),
  );
  const send = (body: Decision) =>
    decide.mutate(body, {
      onSuccess: (answer) => {
        onDecided?.();
        if (answer.decided === "changed") {
          toast(t("agentSettings.changedSinceShown"));
        }
      },
    });
  return { decide, send };
}

export function ApprovalCard({
  approval,
  batch,
  onDecided,
}: {
  approval: Approval;
  /** The most rows the workspace lets one batch cover. */
  batch: number;
  onDecided?: () => void;
}) {
  const { directory } = useWorkspace();
  const [why, setWhy] = useState("");
  // Null while the arguments are not open.
  const [edits, setEdits] = useState<Edits | null>(null);
  const { input, diff } = approval;
  const { decide, send } = useDecide(approval.id, onDecided);
  const forSomeone =
    approval.requested_for !== directory.me.user_id && approval.requested_name
      ? ` · ${t("agentSettings.for", { name: approval.requested_name })}`
      : "";
  const offered = batchOffer(batch);
  return (
    <li className="flex flex-col gap-2 px-4 py-3">
      {/* While editing, the first line names the request and the fields say the rest. */}
      <p className="whitespace-pre-wrap break-words text-fg">
        {edits ? approval.summary.split("\n", 1)[0] : approval.summary}
      </p>
      <p className="text-xs text-fg-tertiary">
        {reason(approval)}
        {forSomeone}
      </p>
      {/* While editing, the fields show what will be written instead. */}
      {!approval.hidden && !edits && !!diff?.length && (
        <BeforeAfter changes={diff} created={approval.tool === "create_issue"} />
      )}
      {input && edits && (
        <>
          {fixed(input).map(([name, value]) => (
            <p key={name} className="break-words text-xs text-fg-secondary">
              {name.replaceAll("_", " ")}: {JSON.stringify(value)}
            </p>
          ))}
          <ApprovalInput input={input} edits={edits} onChange={setEdits} />
        </>
      )}
      {decide.error && errorStatus(decide.error) !== 404 && (
        <p role="alert" className="text-xs text-danger">
          {errorMessage(decide.error)}
        </p>
      )}
      <div className="flex flex-wrap gap-2">
        {/* Nobody approves what they cannot read; refusing it is allowed. */}
        {!approval.hidden && (
          <Button
            size="sm"
            disabled={decide.isPending}
            onClick={() =>
              send({ approve: true, input: input && edits ? edited(input, edits) : undefined })
            }
          >
            {t("agentSettings.approve")}
          </Button>
        )}
        {!approval.hidden && input && editable(input).length > 0 && (
          <Button
            size="sm"
            variant="outline"
            disabled={decide.isPending}
            onClick={() => setEdits(edits ? null : {})}
          >
            {edits ? t("common.cancel") : t("agentSettings.edit")}
          </Button>
        )}
        {/* What is edited is approved alone. */}
        {!approval.hidden && !edits && offered > 0 && canBatch(approval) && (
          <Button
            size="sm"
            variant="outline"
            className="max-sm:order-1"
            disabled={decide.isPending}
            title={t("agentSettings.batch.title", { count: offered })}
            onClick={() => send({ approve: true, batch: offered })}
          >
            {t("agentSettings.batch.approve", { count: offered })}
          </Button>
        )}
        <Button
          size="sm"
          variant="ghost"
          disabled={decide.isPending}
          onClick={() => send({ approve: false, reason: why.trim() || undefined })}
        >
          {t("agentSettings.reject")}
        </Button>
        {/* Read by the agent, with the refusal. */}
        <Input
          aria-label={t("agentSettings.reason")}
          placeholder={t("agentSettings.reason")}
          maxLength={1000}
          value={why}
          onChange={(e) => setWhy(e.target.value)}
          className="h-7 min-w-0 flex-1 basis-40 max-sm:order-2 max-sm:basis-full"
        />
      </div>
    </li>
  );
}
