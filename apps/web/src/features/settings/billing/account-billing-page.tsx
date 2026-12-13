/** Settings → Billing: the account's plan and usage, and the way to the provider's pages. */
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { notFound } from "@tanstack/react-router";
import { useEffect, useState } from "react";
import { errorStatus } from "@/api/errors";
import {
  billingCheckoutMutation,
  billingPortalMutation,
  billingStatusQueryKey,
  billingTeamOptions,
  billingTeamQueryKey,
} from "@/api/generated/@tanstack/react-query.gen";
import { List, Section, Setting } from "@/components/tracklet/page";
import { Button } from "@/components/ui/button";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { ADMIN } from "@/lib/roles";
import { SettingsPage } from "../settings-page";
import { refusal, size, useBillingStatus } from "./account";
import { Meter } from "./parts";
import { PlanChoice } from "./plan-choice";
import { TeamBuy } from "./team-buy";
import { TeamPlan } from "./team-plan";

/** How long a payment just made is waited for, and how often it is asked about. */
const WAITED = 30_000;
const EVERY = 2_000;

/** `from`: the provider's page the reader is coming back from. `onWaited`: its news is in. */
export function AccountBillingPage({
  from,
  onWaited,
}: {
  from?: "paid" | "portal";
  onWaited?: () => void;
}) {
  const [waited, setWaited] = useState(false);
  const updating = from !== undefined && !waited;
  // Its news of a payment or a change may still be on the way.
  useEffect(() => {
    if (!updating) return;
    const timer = setTimeout(() => {
      setWaited(true);
      onWaited?.();
    }, WAITED);
    return () => clearTimeout(timer);
  }, [updating, onWaited]);
  const waiting = () => (updating ? EVERY : false);
  const status = useBillingStatus(waiting);
  const client = useQueryClient();
  const { id, directory } = useWorkspace();
  const teamPath = { path: { workspace_id: id } };
  const team = useQuery({
    ...billingTeamOptions(teamPath),
    // Only admins may ask, and buy.
    enabled: directory.me.role >= ADMIN && status.data?.enabled === true,
    staleTime: 0,
    refetchInterval: waiting,
  });
  // A server from before billing has no such route: the same as one that sells nothing.
  if (status.data?.enabled === false || errorStatus(status.error) === 404) throw notFound();
  const billing = status.data;
  const running = team.data?.running ? team.data : null;
  const choice = team.data?.sells === true && !team.data.running;
  const stale = () => {
    void client.invalidateQueries({ queryKey: billingStatusQueryKey() });
    void client.invalidateQueries({ queryKey: billingTeamQueryKey(teamPath) });
  };
  const planSaid = () => {
    if (!billing) return undefined;
    if (running) return billing.seat ? undefined : t("billing.team.selfless");
    if (!choice) return undefined;
    if (billing.seat) return t("billing.choice.seated");
    return t(billing.plan ? "billing.choice.paid" : "billing.choice.free");
  };

  return (
    <SettingsPage
      title={t("settings.billing")}
      description={t(choice || running ? "billing.choice.description" : "billing.description")}
    >
      {updating && (
        <p role="status" className="rounded-lg border border-subtle bg-raised px-4 py-3 text-fg">
          {t("billing.returned")}
        </p>
      )}
      {(status.isError && !billing) || (team.isError && !team.data) ? (
        <p role="alert" className="text-danger">
          {t("billing.error.load")}
        </p>
      ) : null}
      {billing && (
        <>
          {billing.seat && (
            <div className="rounded-lg border border-brand bg-raised px-4 py-3">
              <p className="font-medium text-fg">{t("billing.seat")}</p>
              <p className="text-fg-tertiary">{t("billing.seat.text")}</p>
            </div>
          )}
          <Section title={t("billing.usage")}>
            <List empty="">
              <li className="flex justify-between gap-3 px-4 py-3">
                <span className="font-medium text-fg">{t("billing.credits")}</span>
                <span className="text-right text-fg-tertiary tabular-nums">
                  {t("billing.credits.left", { count: billing.credits_left })}
                  <br />
                  {t("billing.credits.monthly", { count: billing.monthly_credits })}
                </span>
              </li>
              <Meter
                label={t("billing.storage")}
                used={billing.storage_used_bytes}
                limit={billing.storage_limit_bytes ?? Number.POSITIVE_INFINITY}
                said={
                  billing.storage_limit_bytes == null
                    ? t("billing.storage.used", { used: size(billing.storage_used_bytes) })
                    : t("billing.storage.of", {
                        used: size(billing.storage_used_bytes),
                        limit: size(billing.storage_limit_bytes),
                      })
                }
              />
            </List>
          </Section>
          <Section title={t("billing.plan")} description={planSaid()}>
            <Purchases
              choice={choice}
              plan={billing.plan}
              seat={billing.seat}
              sells={billing.sells}
              onStale={stale}
            />
          </Section>
          {/* Started again when the number of seats changes, as the field shows it. */}
          {running && <TeamPlan key={running.seats} team={running} onChange={stale} />}
        </>
      )}
    </SettingsPage>
  );
}

/** The plan the account is on, and the buttons that leave for the provider. */
function Purchases({
  choice,
  plan,
  seat,
  sells,
  onStale,
}: {
  /** Team plans are sold here too: show the two side by side. */
  choice: boolean;
  plan: boolean;
  seat: boolean;
  sells: boolean;
  onStale: () => void;
}) {
  const [buying, setBuying] = useState(false);
  // So the provider brings the reader back here.
  const query = { workspace: useWorkspace().id };
  const leave = ({ url }: { url: string }) => window.location.assign(url);
  const checkout = useMutation({
    ...billingCheckoutMutation(),
    meta: { quiet: true },
    onSuccess: leave,
    onError: (error) => {
      if (errorStatus(error) === 409) onStale();
    },
  });
  const portal = useMutation({
    ...billingPortalMutation(),
    meta: { quiet: true },
    onSuccess: leave,
  });
  // Also after success, while the browser is still on its way.
  const busy = [checkout, portal].some((m) => m.isPending || m.isSuccess);
  const failed = checkout.error
    ? refusal(checkout.error, checkout.variables.body.product === "plan" ? "plan" : "credits")
    : portal.error
      ? refusal(portal.error, "portal")
      : null;

  const buy = (product: "plan" | "credits") => {
    portal.reset();
    checkout.mutate({ query, body: { product } });
  };

  const others = (
    <div className="flex flex-wrap justify-end gap-2">
      {!plan && !choice && (
        <Button disabled={busy} onClick={() => buy("plan")}>
          {t("billing.subscribe")}
        </Button>
      )}
      <Button variant="outline" disabled={busy} onClick={() => buy("credits")}>
        {t("billing.buyCredits")}
      </Button>
      <Button
        variant="ghost"
        disabled={busy}
        onClick={() => {
          checkout.reset();
          portal.mutate({ query });
        }}
      >
        {t("billing.manage")}
      </Button>
    </div>
  );

  return (
    <>
      {choice ? (
        <>
          <PlanChoice
            plan={plan}
            sells={sells}
            seat={seat}
            busy={busy}
            onIndividual={() => buy("plan")}
            buying={buying}
            onTeam={() => setBuying(!buying)}
          />
          {buying && <TeamBuy onCancel={() => setBuying(false)} onStale={onStale} />}
          {sells && <div className="mt-3">{others}</div>}
        </>
      ) : (
        <List empty="">
          {[
            <Setting
              key="plan"
              title={t(
                seat ? "billing.plan.seat" : plan ? "billing.plan.active" : "billing.plan.free",
              )}
            >
              {sells && others}
            </Setting>,
          ]}
        </List>
      )}
      {failed && (
        <p role="alert" className="mt-2 text-danger">
          {failed}
        </p>
      )}
    </>
  );
}
