/** Settings → Billing: the account's plan and usage, and the way to the provider's pages. */
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { notFound } from "@tanstack/react-router";
import { type ReactNode, useEffect, useState } from "react";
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
import { MemberCard } from "./member-card";
import { Meter } from "./parts";
import { Choice, PlanChoice } from "./plan-choice";
import { monthly } from "./price";
import { Residence } from "./residence";
import { TeamBuy } from "./team-buy";
import { TeamPlan } from "./team-plan";
import { TeamUnpaid } from "./team-unpaid";

/** How long a payment just made is waited for, and how often it is asked about. */
const WAITED = 30_000;
const EVERY = 2_000;

/** `from`: the provider's page the reader is coming back from. `onWaited`: its news is in. */
export function AccountBillingPage({
  from,
  onWaited,
}: {
  from?: "paid" | "added" | "portal";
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
  const status = useBillingStatus({ fresh: true, refetchInterval: waiting });
  const client = useQueryClient();
  const { id, directory, session } = useWorkspace();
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
  // A team plan that could not be charged is put right on the provider's page, not bought again.
  const unpaid = team.data?.payment_failed === true;
  const choice = team.data?.sells === true && !team.data.running && !unpaid;
  const seatedIn = session.workspaces.find((w) => w.id === billing?.seat_workspace_id)?.name;
  // The plan just bought is in: nothing left to say is on the way.
  const welcomed = from === "paid" && (billing?.plan || billing?.seat);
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
      {updating && !welcomed && (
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
          {unpaid && <TeamUnpaid running={running !== null} />}
          <Purchases
            choice={choice}
            // An admin's offer is not known until the team's answer is in.
            deciding={team.isLoading}
            plan={billing.plan}
            seat={billing.seat}
            sells={billing.sells}
            asksResidence={billing.sells_outside_eu}
            taxedPlan={billing.plan_taxed}
            said={planSaid()}
            onStale={stale}
            card={
              (billing.plan || billing.seat) && (
                <div className="flex flex-col gap-3">
                  {welcomed && <p className="font-medium text-fg">{t("billing.card.welcome")}</p>}
                  <MemberCard
                    name={session.account.name}
                    workspace={seatedIn}
                    seat={billing.seat}
                    since={billing.member_since}
                    arrive={from === "paid"}
                  />
                  {billing.seat ? (
                    <div>
                      <p className="font-medium text-fg">
                        {seatedIn && billing.seat_workspace_id !== id
                          ? t("billing.seat.from", { name: seatedIn })
                          : t("billing.seat")}
                      </p>
                      <p className="text-fg-tertiary">{t("billing.seat.text")}</p>
                    </div>
                  ) : (
                    // Beside the two offers, the current one already says it.
                    !choice && <p className="font-medium text-fg">{t("billing.plan.active")}</p>
                  )}
                  {billing.plan_taxed && !choice && (
                    <p className="text-fg-tertiary">
                      {t("billing.plan.taxed", { price: monthly() })}
                    </p>
                  )}
                </div>
              )
            }
          >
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
          </Purchases>
          {/* Started again when the number of seats changes, as the field shows it. */}
          {running && <TeamPlan key={running.seats} team={running} onChange={stale} />}
        </>
      )}
    </SettingsPage>
  );
}

/**
 * The plan the account is on, then what it uses, then the payments: the buttons that leave for the
 * provider.
 */
function Purchases({
  choice,
  deciding,
  plan,
  seat,
  sells,
  asksResidence,
  taxedPlan,
  said,
  card,
  children,
  onStale,
}: {
  /** Team plans are sold here too: show the two side by side. */
  choice: boolean;
  /** Whether team plans are sold is still being asked. */
  deciding: boolean;
  plan: boolean;
  seat: boolean;
  sells: boolean;
  /** The plan and credits are sold another way outside the EU. */
  asksResidence: boolean;
  /** The person pays for the plan as a buyer outside the EU. */
  taxedPlan: boolean;
  /** What is said under the plan's title. */
  said?: string;
  /** The member card, for someone who pays or has a seat. */
  card?: ReactNode;
  /** What stands between the plan and the payments. */
  children: ReactNode;
  onStale: () => void;
}) {
  const [buying, setBuying] = useState(false);
  // Unanswered: what their subscription was bought as, else the EU.
  const [picked, setOutside] = useState<boolean>();
  const outside = picked ?? taxedPlan;
  const taxed = asksResidence && outside;
  const per = t(
    // A plan already paid for is priced as it was bought, whatever is picked for credits.
    (plan ? taxedPlan : taxed)
      ? "billing.choice.individual.priceTaxed"
      : "billing.choice.individual.price",
  );
  // Asked beside the plan while it is offered, else beside the credits.
  const offered = !plan && !seat;
  const residence = asksResidence ? (
    <Residence outside={outside} onChange={setOutside} />
  ) : undefined;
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
    const outside_eu = taxed ? true : undefined;
    checkout.mutate({ query, body: { product, outside_eu } });
  };

  const paying = plan || seat;
  return (
    <>
      <Section
        title={t("billing.plan")}
        description={
          said ?? (paying || choice ? undefined : sells ? t("billing.offer.free") : undefined)
        }
      >
        {card}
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
              individualPer={per}
              residence={residence}
            />
            {buying && <TeamBuy onCancel={() => setBuying(false)} onStale={onStale} />}
          </>
        ) : !paying && sells && !deciding ? (
          <ul>
            <Choice
              name={t("billing.choice.individual")}
              per={per}
              text={t("billing.choice.individual.text")}
              includes={t("billing.choice.includes")}
              ink
            >
              {residence}
              <Button className="paid-button" disabled={busy} onClick={() => buy("plan")}>
                {t("billing.subscribe")}
              </Button>
            </Choice>
          </ul>
        ) : (
          !paying &&
          !sells && (
            <List empty="">
              {[
                <Setting key="plan" title={t("billing.plan.free")}>
                  {null}
                </Setting>,
              ]}
            </List>
          )
        )}
        {failed && (
          <p role="alert" className="text-danger">
            {failed}
          </p>
        )}
      </Section>
      {children}
      {sells && (
        <Section title={t("billing.payments")}>
          {!offered && residence}
          <List empty="">
            {[
              <Setting key="credits" title={t("billing.payments.credits")}>
                <Button variant="outline" disabled={busy} onClick={() => buy("credits")}>
                  {t("billing.buyCredits")}
                </Button>
              </Setting>,
              <Setting key="manage" title={t("billing.payments.manage")}>
                <Button
                  variant="outline"
                  disabled={busy}
                  onClick={() => {
                    checkout.reset();
                    portal.mutate({ query });
                  }}
                >
                  {t("billing.manage")}
                </Button>
              </Setting>,
            ]}
          </List>
        </Section>
      )}
    </>
  );
}
