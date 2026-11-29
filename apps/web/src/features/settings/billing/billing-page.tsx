/**
 * A preview of billing, with made-up data: nothing is read from the server, saved or charged.
 * It exists to look at the screens before deciding whether to build billing at all, and is only
 * in builds made with `VITE_BILLING_PREVIEW=1`.
 */
import { CircleAlert } from "lucide-react";
import { useState } from "react";
import { toast } from "sonner";
import { Select } from "@/components/tracklet/form";
import { List, Row, Section, Setting } from "@/components/tracklet/page";
import { Button } from "@/components/ui/button";
import { SettingsPage } from "../settings-page";
import { DAY, entitlement } from "./entitlement";
import { Banner, Checkout, Meter, Plans } from "./parts";
import { type Period, PRICE, SCENARIOS, type ScenarioId, scenario } from "./scenarios";
import { day, euros, inApps, notice, PLAN } from "./words";

const nothing = () => toast("Preview: the payment provider's portal would open here.");

export function BillingPage({ start = "free" }: { start?: ScenarioId }) {
  const [now] = useState(() => Date.now());
  const [situation, setSituation] = useState<ScenarioId>(start);
  const [admin, setAdmin] = useState(true);
  const [period, setPeriod] = useState<Period>("monthly");
  const [buying, setBuying] = useState(false);

  const facts = scenario(situation, now);
  const has = entitlement(facts, now);
  const said = notice(facts, has);
  const sub = facts.subscription;
  const paying = sub && sub.status !== "trialing";
  const seats = sub?.seats ?? facts.members;
  const owes = has.state !== "active";

  return (
    <SettingsPage title="Billing" description="One plan for the workspace, paid per seat.">
      <fieldset className="flex flex-wrap items-center gap-3 rounded-lg border border-dashed border-strong px-4 py-3">
        <legend className="px-1 text-xs font-medium text-fg-meta">Preview</legend>
        <p className="min-w-0 flex-1 basis-56 text-xs text-fg-tertiary">
          Made-up data and example prices. Nothing is saved or charged.
        </p>
        <Select
          aria-label="Situation"
          value={situation}
          onChange={(e) => setSituation(e.target.value as ScenarioId)}
        >
          {SCENARIOS.map((each) => (
            <option key={each.id} value={each.id}>
              {each.label}
            </option>
          ))}
        </Select>
        <Select
          aria-label="Seen as"
          value={admin ? "admin" : "member"}
          onChange={(e) => setAdmin(e.target.value === "admin")}
        >
          <option value="admin">Admin</option>
          <option value="member">Member</option>
        </Select>
      </fieldset>

      {said && (
        <Banner
          notice={said}
          action={
            admin &&
            said.tone !== "info" && (
              <Button size="sm" onClick={nothing}>
                Update payment method
              </Button>
            )
          }
        />
      )}

      <Section title="Plan">
        <List empty="">
          {[
            <Setting
              key="plan"
              title={`${PLAN[has.plan]} plan`}
              description={
                sub?.status === "trialing"
                  ? "Trying it, no card given."
                  : paying
                    ? `${seats} seats, ${euros(seats * PRICE.monthly)} a month before tax.`
                    : "No payment."
              }
            >
              {admin &&
                (paying ? (
                  <Button variant="outline" size="sm" onClick={nothing}>
                    Manage billing
                  </Button>
                ) : (
                  <Button size="sm" onClick={() => setBuying(true)}>
                    {sub ? "Choose a plan" : "Upgrade"}
                  </Button>
                ))}
            </Setting>,
            ...(paying && !owes
              ? [
                  <Setting
                    key="next"
                    title={sub.cancels ? "Ends" : "Next payment"}
                    description={day(sub.periodEnd)}
                  >
                    {admin && sub.cancels && (
                      <Button variant="outline" size="sm" onClick={() => setSituation("paid")}>
                        Keep the plan
                      </Button>
                    )}
                  </Setting>,
                ]
              : []),
            ...(admin
              ? []
              : [
                  <Row key="member">
                    <p className="text-fg-tertiary">Only admins can change the plan.</p>
                  </Row>,
                ]),
          ]}
        </List>
      </Section>

      <Section title="Usage">
        <ul className="divide-y divide-subtle rounded-lg border border-subtle bg-raised">
          <Meter
            label="Members"
            used={facts.members}
            limit={has.limits.members}
            said={
              Number.isFinite(has.limits.members)
                ? `${facts.members} of ${has.limits.members}`
                : `${facts.members} of ${seats} seats`
            }
          />
          <Meter
            label="Files"
            used={facts.storageGb}
            limit={has.limits.storageGb}
            said={`${facts.storageGb} GB of ${has.limits.storageGb} GB`}
          />
          <Meter
            label="Agent tokens today"
            used={facts.agentTokensToday}
            limit={has.limits.agentDayTokens}
            said={`${facts.agentTokensToday.toLocaleString("en-GB")} of ${has.limits.agentDayTokens.toLocaleString("en-GB")}`}
          />
        </ul>
      </Section>

      <Section
        title="Plans"
        description="Over a limit, nothing is removed: only adding more is refused."
      >
        <Plans
          current={has.plan}
          period={period}
          onPeriod={setPeriod}
          onChoose={admin ? () => setBuying(true) : undefined}
        />
      </Section>

      {admin && facts.invoices.length > 0 && (
        <Section title="Invoices">
          <List empty="No invoices">
            {facts.invoices.map((invoice) => (
              <Row key={invoice.at}>
                <span className="mr-auto text-fg">{day(invoice.at)}</span>
                <span className="text-fg-secondary tabular-nums">{euros(invoice.amount)}</span>
                {invoice.paid ? (
                  <span className="text-fg-tertiary">Paid</span>
                ) : (
                  // The words stay in the text colour: red text this small is too faint when light.
                  <span className="flex items-center gap-1 font-medium text-fg">
                    <CircleAlert size={14} aria-hidden className="text-danger" />
                    Failed
                  </span>
                )}
                <Button variant="ghost" size="sm" onClick={nothing}>
                  View
                </Button>
              </Row>
            ))}
          </List>
        </Section>
      )}

      <Section title="In the desktop and phone apps" description="No price, button or link to buy.">
        <List empty="">
          {[
            <Row key="words">
              <p className="text-fg-secondary">{inApps(facts, has)}</p>
            </Row>,
          ]}
        </List>
      </Section>

      <Checkout
        key={`${situation}-${buying}`}
        open={buying}
        seats={facts.members}
        period={period}
        onClose={() => setBuying(false)}
        onDone={() => {
          setBuying(false);
          setSituation("paid");
          toast(`Preview: paid. The next invoice would be on ${day(now + 30 * DAY)}.`);
        }}
      />
    </SettingsPage>
  );
}
