/**
 * The card of someone who pays, or who has a seat: their name, their plan and since when.
 * Nothing on it is made up, and what the server does not say is left off.
 */

import type { PointerEvent } from "react";
import { WorkspaceMark } from "@/components/tracklet/logo";
import { language, t } from "@/i18n";

/** The short track of a moving thing over a few exposures, which is what a tracklet is. */
const TRACK = [
  { x: 212, y: 166, r: 2, o: 0.25 },
  { x: 223, y: 131, r: 2.5, o: 0.4 },
  { x: 243, y: 100, r: 3, o: 0.6 },
  { x: 272, y: 74, r: 3.5, o: 0.8 },
  { x: 314, y: 55, r: 5, o: 1 },
];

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
  card.style.setProperty("--my", `${(y * 100).toFixed(1)}%`);
}

function rest(event: PointerEvent<HTMLDivElement>) {
  const card = event.currentTarget;
  delete card.dataset.held;
  for (const name of ["--rx", "--ry", "--mx", "--my"]) card.style.removeProperty(name);
}

export function MemberCard({
  name,
  seat,
  since,
  arrive = false,
}: {
  name: string;
  /** A workspace gives the seat; otherwise the account pays for itself. */
  seat: boolean;
  /** Unix seconds. */
  since?: number | null;
  /** The payment was just made: the card makes its entrance. */
  arrive?: boolean;
}) {
  const plan = t(seat ? "billing.card.seat" : "billing.card.individual");
  return (
    <figure className="member-card-stage" data-arrive={arrive || undefined}>
      <div
        className="member-card"
        onPointerMove={lean}
        onPointerDown={lean}
        onPointerLeave={rest}
        onPointerCancel={rest}
      >
        <svg viewBox="0 0 340 214" preserveAspectRatio="xMidYMid slice" aria-hidden="true">
          {[60, 100, 140, 180, 220, 260].map((r) => (
            <circle
              key={r}
              cx="350"
              cy="190"
              r={r}
              fill="none"
              stroke="#fff"
              strokeOpacity={r === 140 ? 0.22 : 0.07}
            />
          ))}
          <g className="member-card-track" fill="#ffc69a">
            {TRACK.map((dot, i) => (
              <g key={dot.x} style={{ "--i": i } as React.CSSProperties}>
                {i === TRACK.length - 1 && (
                  <circle cx={dot.x} cy={dot.y} r="13" fillOpacity="0.22" />
                )}
                <circle cx={dot.x} cy={dot.y} r={dot.r} fillOpacity={dot.o} />
              </g>
            ))}
          </g>
        </svg>
        <div className="member-card-foil" />
        <div className="member-card-glare" />
        <figcaption className="relative flex h-full flex-col justify-between p-5">
          <span className="flex items-center gap-2 text-title font-semibold">
            <WorkspaceMark size={18} />
            Tracklet
          </span>
          <span className="flex min-w-0 flex-col gap-0.5">
            <span className="truncate text-heading font-semibold">{name}</span>
            <span className="flex flex-wrap gap-x-3 text-xs text-white/75">
              <span>{plan}</span>
              {since != null && (
                <span>
                  {t("billing.card.since", {
                    date: new Intl.DateTimeFormat(language, { dateStyle: "long" }).format(
                      since * 1000,
                    ),
                  })}
                </span>
              )}
            </span>
          </span>
        </figcaption>
      </div>
    </figure>
  );
}
