/** Who the plan is for: one person, or seats that an admin pays for the workspace. */
import { cn } from "cn";
import { Check } from "lucide-react";
import type { ReactNode } from "react";
import { Button } from "@/components/ui/button";
import { language, t } from "@/i18n";

/** A month of the individual plan, and of one seat, tax included. */
const PRICE = 9;

const price = () =>
  new Intl.NumberFormat(language, {
    style: "currency",
    currency: "EUR",
    maximumFractionDigits: 0,
  }).format(PRICE);

function Choice({
  name,
  per,
  text,
  includes,
  current,
  children,
}: {
  name: string;
  per: string;
  text: string;
  includes: string;
  current?: boolean;
  children?: ReactNode;
}) {
  return (
    <li
      aria-label={name}
      className={cn(
        "flex flex-col gap-3 rounded-lg border bg-raised p-4",
        current ? "border-brand" : "border-subtle",
      )}
    >
      <div className="flex items-baseline justify-between gap-2">
        <h4 className="text-title font-semibold text-fg">{name}</h4>
        {current && <span className="text-xs text-fg-tertiary">{t("billing.choice.current")}</span>}
      </div>
      <p className="text-fg-tertiary">
        <span className="text-heading font-semibold text-fg tabular-nums">{price()}</span> {per}
      </p>
      <p className="text-fg-secondary">{text}</p>
      <p className="mb-1 flex gap-2 text-fg-secondary">
        <Check size={14} aria-hidden className="mt-0.5 shrink-0 text-fg-meta" />
        {includes}
      </p>
      {children && <div className="mt-auto flex flex-col">{children}</div>}
    </li>
  );
}

export function PlanChoice({
  plan,
  sells,
  busy,
  onIndividual,
}: {
  /** The account already has the individual plan. */
  plan: boolean;
  sells: boolean;
  busy: boolean;
  onIndividual: () => void;
}) {
  return (
    <div className="flex flex-col gap-2">
      <ul className="grid gap-3 sm:grid-cols-2">
        <Choice
          name={t("billing.choice.individual")}
          per={t("billing.choice.individual.price")}
          text={t("billing.choice.individual.text")}
          includes={t("billing.choice.includes")}
          current={plan}
        >
          {sells && !plan && (
            <Button disabled={busy} onClick={onIndividual}>
              {t("billing.subscribe")}
            </Button>
          )}
        </Choice>
        <Choice
          name={t("billing.choice.team")}
          per={t("billing.choice.team.price")}
          text={t("billing.choice.team.text")}
          includes={t("billing.choice.includesSeat")}
        >
          {/* Sample: the number of seats and the payment are the next screen. */}
          <Button disabled={busy}>{t("billing.choice.team.button")}</Button>
        </Choice>
      </ul>
      <p className="text-xs text-fg-tertiary">{t("billing.choice.tax")}</p>
    </div>
  );
}
