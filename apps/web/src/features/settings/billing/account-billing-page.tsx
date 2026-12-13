/** Settings → Billing: the account's plan and usage, and the way to the provider's pages. */
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { notFound } from "@tanstack/react-router";
import { errorStatus } from "@/api/errors";
import {
  billingCheckoutMutation,
  billingPortalMutation,
  billingStatusQueryKey,
  billingTeamOptions,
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

export function AccountBillingPage() {
  const status = useBillingStatus();
  const client = useQueryClient();
  const { id, directory } = useWorkspace();
  const team = useQuery({
    ...billingTeamOptions({ path: { workspace_id: id } }),
    // Only admins may ask, and buy.
    enabled: directory.me.role >= ADMIN && status.data?.enabled === true,
    staleTime: 0,
  });
  // A server from before billing has no such route: the same as one that sells nothing.
  if (status.data?.enabled === false || errorStatus(status.error) === 404) throw notFound();
  const billing = status.data;
  // A running team plan and a seat have screens of their own, not made yet.
  const choice = team.data?.sells === true && !team.data.running && billing?.seat !== true;

  return (
    <SettingsPage
      title={t("settings.billing")}
      description={t(choice ? "billing.choice.description" : "billing.description")}
    >
      {status.isError && !billing && (
        <p role="alert" className="text-danger">
          {t("billing.error.load")}
        </p>
      )}
      {billing && (
        <>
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
          <Section
            title={t("billing.plan")}
            description={
              choice ? t(billing.plan ? "billing.choice.paid" : "billing.choice.free") : undefined
            }
          >
            <Purchases
              choice={choice}
              plan={billing.plan}
              sells={billing.sells}
              onStale={() => client.invalidateQueries({ queryKey: billingStatusQueryKey() })}
            />
          </Section>
        </>
      )}
    </SettingsPage>
  );
}

/** The plan the account is on, and the buttons that leave for the provider. */
function Purchases({
  choice,
  plan,
  sells,
  onStale,
}: {
  /** Team plans are sold here too: show the two side by side. */
  choice: boolean;
  plan: boolean;
  sells: boolean;
  onStale: () => void;
}) {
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
    checkout.mutate({ body: { product } });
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
          portal.mutate({});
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
          <PlanChoice plan={plan} sells={sells} busy={busy} onIndividual={() => buy("plan")} />
          {sells && others}
        </>
      ) : (
        <List empty="">
          {[
            <Setting key="plan" title={t(plan ? "billing.plan.active" : "billing.plan.free")}>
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
