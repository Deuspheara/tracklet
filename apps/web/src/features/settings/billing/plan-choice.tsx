/** Who the plan is for: one person, or seats that an admin pays for the workspace. */
import { cn } from "cn";
import { Check } from "lucide-react";
import type { ReactNode } from "react";
import { Button } from "@/components/ui/button";
import { t } from "@/i18n";
import { monthly } from "./price";

export function Choice({
  name,
  per,
  text,
  includes,
  current,
  ink = false,
  children,
}: {
  name: string;
  per: string;
  text: string;
  includes: string;
  current?: boolean;
  /** The one offer printed in solid ink. */
  ink?: boolean;
  children?: ReactNode;
}) {
  return (
    <li
      aria-label={name}
      data-ink={ink || undefined}
      className={cn("paid-card flex flex-col gap-3 rounded-lg border p-5", current && "border-fg")}
    >
      <div className="flex items-baseline justify-between gap-2">
        <h4 className="font-mono text-xs tracking-wider text-fg uppercase">{name}</h4>
        {current && <span className="text-xs text-fg-tertiary">{t("billing.choice.current")}</span>}
      </div>
      <p className="border-b border-current/20 pb-3 text-fg-tertiary">
        <span className="paid-figure inline-block text-[44px] leading-12 text-fg">{monthly()}</span>{" "}
        {per}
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
  seat,
  busy,
  onIndividual,
  buying,
  onTeam,
  individualPer,
  residence,
}: {
  /** The account already has the individual plan. */
  plan: boolean;
  sells: boolean;
  /** A workspace gives this person a seat: nothing of theirs to pay. */
  seat: boolean;
  busy: boolean;
  onIndividual: () => void;
  /** The team's seats are being chosen under the two cards. */
  buying: boolean;
  onTeam: () => void;
  /** What is said after the individual price. */
  individualPer: string;
  /** What is asked before the individual plan is bought. */
  residence?: ReactNode;
}) {
  return (
    <ul className="grid gap-3 sm:grid-cols-2">
      <Choice
        name={t("billing.choice.individual")}
        per={individualPer}
        text={t("billing.choice.individual.text")}
        includes={t("billing.choice.includes")}
        current={plan && !seat}
        ink={!plan && !seat}
      >
        {sells && !plan && (
          <>
            {residence}
            <Button className="paid-button" disabled={busy} onClick={onIndividual}>
              {t("billing.subscribe")}
            </Button>
          </>
        )}
      </Choice>
      <Choice
        name={t("billing.choice.team")}
        per={t("billing.choice.team.price")}
        text={t("billing.choice.team.text")}
        includes={t("billing.choice.includesSeat")}
      >
        <Button variant="outline" aria-expanded={buying} disabled={busy} onClick={onTeam}>
          {t("billing.choice.team.button")}
        </Button>
      </Choice>
    </ul>
  );
}
