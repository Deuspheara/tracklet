/** Buying a team plan: how many seats, what they cost, and the way to the payment page. */
import { useMutation } from "@tanstack/react-query";
import { useState } from "react";
import { errorStatus } from "@/api/errors";
import { billingTeamCheckoutMutation } from "@/api/generated/@tanstack/react-query.gen";
import { Button } from "@/components/ui/button";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { refusal } from "./account";
import { monthly } from "./price";
import { SeatCount, seatsIn } from "./seat-count";

export function TeamBuy({ onCancel, onStale }: { onCancel: () => void; onStale: () => void }) {
  const { id, directory } = useWorkspace();
  // One seat for each person of the workspace, to start from. Agents need none.
  const people = directory.users.filter((u) => u.role != null && !u.is_agent).length;
  const [typed, setTyped] = useState(String(Math.max(people, 1)));
  const seats = seatsIn(typed);
  const checkout = useMutation({
    ...billingTeamCheckoutMutation(),
    meta: { quiet: true },
    onSuccess: ({ url }) => window.location.assign(url),
    onError: (error) => {
      if (errorStatus(error) === 409) onStale();
    },
  });
  // Also after success, while the browser is still on its way.
  const busy = checkout.isPending || checkout.isSuccess;

  return (
    <form
      aria-label={t("billing.team.buy")}
      className="mt-3 flex flex-col gap-3 rounded-lg border border-subtle bg-raised p-4"
      onSubmit={(e) => {
        e.preventDefault();
        if (seats) checkout.mutate({ path: { workspace_id: id }, body: { seats } });
      }}
    >
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <p className="font-medium text-fg">{t("billing.team.seats")}</p>
          <p className="text-xs text-fg-tertiary">{t("billing.team.people", { count: people })}</p>
        </div>
        <SeatCount value={typed} onChange={setTyped} autoFocus />
      </div>
      <p
        aria-live="polite"
        className="flex flex-wrap items-baseline justify-between gap-2 border-subtle border-t pt-3"
      >
        {seats ? (
          <>
            <span className="text-fg-tertiary">
              {t("billing.team.sum", { count: seats, price: monthly() })}
            </span>
            <span className="text-fg-tertiary">
              <span className="text-heading font-semibold text-fg tabular-nums">
                {monthly(seats)}
              </span>{" "}
              {t("billing.choice.individual.price")}
            </span>
          </>
        ) : (
          <span className="text-danger">{t("billing.team.seatsWrong")}</span>
        )}
      </p>
      <p className="text-fg-secondary">{t("billing.team.payer")}</p>
      <div className="flex flex-wrap justify-end gap-2">
        <Button type="button" variant="ghost" disabled={busy} onClick={onCancel}>
          {t("common.cancel")}
        </Button>
        <Button type="submit" disabled={busy || !seats}>
          {t("billing.team.pay")}
        </Button>
      </div>
      {checkout.error && (
        <p role="alert" className="text-danger">
          {refusal(checkout.error, "plan")}
        </p>
      )}
    </form>
  );
}
