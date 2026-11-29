/** The pieces of the billing preview: the notice, a meter, the plans and the stand-in checkout. */
import { cn } from "cn";
import { Check } from "lucide-react";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogDescription, DialogTitle } from "@/components/ui/dialog";
import { LIMITS, type Plan } from "./entitlement";
import { type Period, PRICE } from "./scenarios";
import { euros, type Notice, PLAN } from "./words";

const TONES = {
  info: "border-strong",
  warn: "border-warn",
  danger: "border-danger",
} as const;

export function Banner({ notice, action }: { notice: Notice; action?: React.ReactNode }) {
  return (
    <div
      role="status"
      className={cn(
        "flex flex-wrap items-center gap-3 rounded-lg border border-l-4 bg-raised px-4 py-3",
        TONES[notice.tone],
      )}
    >
      <div className="min-w-0 flex-1 basis-64">
        <p className="font-medium text-fg">{notice.title}</p>
        <p className="text-xs text-fg-tertiary">{notice.text}</p>
      </div>
      {action}
    </div>
  );
}

/** How much of a limit is used. */
export function Meter({
  label,
  used,
  limit,
  said,
}: {
  label: string;
  used: number;
  limit: number;
  said: string;
}) {
  const bounded = Number.isFinite(limit);
  const share = bounded ? Math.min(used / limit, 1) : 0;
  return (
    <li className="flex flex-col gap-1.5 px-4 py-3">
      <div className="flex justify-between gap-3">
        <span className="font-medium text-fg">{label}</span>
        <span className="text-fg-tertiary tabular-nums">{said}</span>
      </div>
      {bounded && (
        <meter className="sr-only" aria-label={label} min={0} max={limit} value={used}>
          {said}
        </meter>
      )}
      {bounded && (
        <div aria-hidden className="h-1.5 overflow-hidden rounded-full bg-control">
          <div
            className={cn("h-full rounded-full", share >= 0.9 ? "bg-warn" : "bg-brand")}
            style={{ width: `${share * 100}%` }}
          />
        </div>
      )}
    </li>
  );
}

const tokens = (n: number) => n.toLocaleString("en-GB");

function features(plan: Plan) {
  const limits = LIMITS[plan];
  return [
    Number.isFinite(limits.members) ? `Up to ${limits.members} members` : "Any number of members",
    `${limits.storageGb} GB of files`,
    `${tokens(limits.agentDayTokens)} agent tokens a day`,
    plan === "team" ? "GitHub and webhooks" : "Desktop, web and phone apps",
  ];
}

export function Plans({
  current,
  period,
  onPeriod,
  onChoose,
}: {
  current: Plan;
  period: Period;
  onPeriod: (period: Period) => void;
  /** Absent for someone who may not buy. */
  onChoose?: () => void;
}) {
  return (
    <div className="flex flex-col gap-3">
      <fieldset className="flex w-fit gap-1 rounded-full border border-subtle p-0.5">
        <legend className="sr-only">Billed</legend>
        {(["monthly", "yearly"] as const).map((each) => (
          <Button
            key={each}
            size="sm"
            variant={period === each ? "secondary" : "ghost"}
            aria-pressed={period === each}
            className="rounded-full"
            onClick={() => onPeriod(each)}
          >
            {each === "monthly" ? "Monthly" : "Yearly"}
          </Button>
        ))}
      </fieldset>
      <ul className="grid gap-3 sm:grid-cols-2">
        {(["free", "team"] as const).map((plan) => (
          <li
            key={plan}
            className={cn(
              "flex flex-col gap-3 rounded-lg border bg-raised p-4",
              plan === current ? "border-brand" : "border-subtle",
            )}
          >
            <div className="flex items-baseline justify-between gap-2">
              <h4 className="text-title font-semibold text-fg">{PLAN[plan]}</h4>
              {plan === current && <span className="text-xs text-fg-tertiary">Current plan</span>}
            </div>
            <p className="text-fg-tertiary">
              <span className="text-heading font-semibold text-fg tabular-nums">
                {euros(plan === "free" ? 0 : PRICE[period])}
              </span>
              {plan === "team" && " per seat a month"}
            </p>
            <ul className="flex flex-col gap-1.5">
              {features(plan).map((feature) => (
                <li key={feature} className="flex items-center gap-2 text-fg-secondary">
                  <Check size={14} aria-hidden className="shrink-0 text-fg-meta" />
                  {feature}
                </li>
              ))}
            </ul>
            {plan === "team" && current === "free" && onChoose && (
              <Button className="mt-auto" onClick={onChoose}>
                Upgrade to Team
              </Button>
            )}
          </li>
        ))}
      </ul>
    </div>
  );
}

/**
 * Where the payment provider's own page would open. It asks for nothing: card details never
 * reach this app.
 */
export function Checkout({
  open,
  seats,
  period,
  onClose,
  onDone,
}: {
  open: boolean;
  seats: number;
  period: Period;
  onClose: () => void;
  onDone: () => void;
}) {
  const [count, setCount] = useState(seats);
  const months = period === "yearly" ? 12 : 1;
  const total = count * PRICE[period] * months;
  return (
    <Dialog open={open} onOpenChange={(next) => !next && onClose()}>
      <DialogContent className="flex flex-col gap-4">
        <DialogTitle>Stand-in checkout</DialogTitle>
        <DialogDescription>
          The payment provider's page would open here. This preview takes no card and charges
          nothing.
        </DialogDescription>
        <div className="flex items-center justify-between gap-3">
          <span className="text-fg">Seats</span>
          <div className="flex items-center gap-2">
            <Button
              variant="outline"
              size="icon-sm"
              aria-label="One seat less"
              disabled={count <= seats}
              onClick={() => setCount(count - 1)}
            >
              −
            </Button>
            <output className="w-8 text-center tabular-nums">{count}</output>
            <Button
              variant="outline"
              size="icon-sm"
              aria-label="One seat more"
              onClick={() => setCount(count + 1)}
            >
              +
            </Button>
          </div>
        </div>
        <p className="flex justify-between border-t border-subtle pt-3 font-medium text-fg">
          <span>{period === "yearly" ? "Each year" : "Each month"}, before tax</span>
          <span className="tabular-nums">{euros(total)}</span>
        </p>
        <div className="flex justify-end gap-2">
          <Button variant="ghost" onClick={onClose}>
            Cancel
          </Button>
          <Button onClick={onDone}>Pretend to pay</Button>
        </div>
      </DialogContent>
    </Dialog>
  );
}
