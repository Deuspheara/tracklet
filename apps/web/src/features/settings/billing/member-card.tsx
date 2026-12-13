/**
 * The card of someone who pays, or who has a seat: their name, their plan and since when.
 * Nothing on it is made up, and what the server does not say is left off.
 */

import { Check } from "lucide-react";
import type { PointerEvent } from "react";
import { Glyph } from "@/components/tracklet/glyph";
import { language, t } from "@/i18n";
import done from "../../../../../../assets/icons/tracklet/status-done.svg?raw";

const still = () => window.matchMedia?.("(prefers-reduced-motion: reduce)").matches === true;

function lean(event: PointerEvent<HTMLDivElement>) {
  if (still()) return;
  const card = event.currentTarget;
  const box = card.getBoundingClientRect();
  const x = Math.min(Math.max((event.clientX - box.left) / box.width, 0), 1);
  const y = Math.min(Math.max((event.clientY - box.top) / box.height, 0), 1);
  card.dataset.held = "";
  card.style.setProperty("--rx", `${((0.5 - y) * 14).toFixed(2)}deg`);
  card.style.setProperty("--ry", `${((x - 0.5) * 18).toFixed(2)}deg`);
  card.style.setProperty("--mx", `${(x * 100).toFixed(1)}%`);
}

function rest(event: PointerEvent<HTMLDivElement>) {
  const card = event.currentTarget;
  delete card.dataset.held;
  for (const name of ["--rx", "--ry", "--mx"]) card.style.removeProperty(name);
}

export function MemberCard({
  name,
  workspace,
  seat,
  since,
  arrive = false,
}: {
  name: string;
  /** The name of the workspace that gives the seat; left off while unknown. */
  workspace?: string;
  /** A workspace gives the seat; otherwise the account pays for itself, in all its workspaces. */
  seat: boolean;
  /** Unix seconds. */
  since?: number | null;
  /** The payment was just made: the seal is stamped. */
  arrive?: boolean;
}) {
  const fields = [
    (!seat || workspace !== undefined) && [
      t("billing.card.workspace"),
      seat ? workspace : t("billing.card.everywhere"),
    ],
    since != null && [
      t("billing.card.since"),
      new Intl.DateTimeFormat(language, { dateStyle: "medium" }).format(since * 1000),
    ],
    [t("billing.card.plan"), t(seat ? "billing.card.seat" : "billing.choice.individual")],
  ].filter((field) => field !== false);
  return (
    <figure className="member-card-stage" data-arrive={arrive || undefined}>
      <div
        className="member-card"
        onPointerMove={lean}
        onPointerDown={lean}
        onPointerLeave={rest}
        onPointerCancel={rest}
      >
        <figcaption className="flex h-full flex-col p-5">
          <span className="flex items-center gap-2.5">
            <span className="member-card-seal" aria-hidden>
              <Check size={23} strokeWidth={3.5} />
            </span>
            <span className="paid-figure text-title">Tracklet</span>
            {/* The mark an issue wears once it is done: the plan is on. */}
            <span className="member-card-value ml-auto flex items-center gap-1.5">
              <Glyph svg={done} size={13} color="var(--t-accent)" />
              {t("billing.card.active")}
            </span>
          </span>
          <span className="mt-auto flex min-w-0 flex-col">
            <span className="member-card-label">{t("billing.card.member")}</span>
            <span className="paid-figure truncate text-[30px] leading-9">{name}</span>
          </span>
          <dl className="mt-2.5 flex gap-3 border-t border-(--t-border-strong) pt-2.5">
            {fields.map(([label, value]) => (
              <div key={label} className="flex min-w-0 flex-col first:flex-1">
                <dt className="member-card-label">{label}</dt>
                <dd className="member-card-value">{value}</dd>
              </div>
            ))}
          </dl>
        </figcaption>
      </div>
    </figure>
  );
}
