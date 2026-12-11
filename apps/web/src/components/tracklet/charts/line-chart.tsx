/**
 * Series over the same moments as lines, with a legend, a crosshair that reads every series at
 * once, and the same figures as a table.
 */

import { useCallback, useState } from "react";
import { t } from "@/i18n";
import { short, ticks } from "./scale";

export interface Series {
  label: string;
  /** A text colour class, which the line and its legend mark take. */
  color: string;
  /** Drawn dashed: a backdrop the others are read against. */
  context?: boolean;
  values: number[];
}

const H = 180;
const LEFT = 32;
const BOTTOM = 20;
const TOP = 8;

export function LineChart({
  title,
  series,
  moments,
  length = moments.length,
}: {
  title: string;
  series: Series[];
  /** What each place along the axis is called. */
  moments: string[];
  /** Places along the axis, when it reaches past the data. */
  length?: number;
}) {
  const [at, setAt] = useState<number | null>(null);
  const [table, setTable] = useState(false);
  // Drawn at its real width, so that the lettering keeps its size in a narrow panel.
  const [frame, W] = useWidth();
  const axis = ticks(Math.max(0, ...series.flatMap((s) => s.values)));
  const top = axis.at(-1) ?? 1;
  const x = (i: number) => LEFT + (i * (W - LEFT - 8)) / Math.max(1, length - 1);
  const y = (v: number) => TOP + (1 - v / top) * (H - TOP - BOTTOM);
  const place = at === null ? null : Math.min(at, moments.length - 1);

  return (
    <figure className="m-0">
      <figcaption className="mb-1 flex flex-wrap items-center gap-x-3 gap-y-1">
        <span className="mr-auto font-medium text-fg">{title}</span>
        {series.map((s) => (
          <span key={s.label} className="flex items-center gap-1.5 text-xs text-fg-secondary">
            <svg width="14" height="4" aria-hidden className={s.color}>
              <line
                x1="0"
                x2="14"
                y1="2"
                y2="2"
                stroke="currentColor"
                strokeWidth="2"
                strokeDasharray={s.context ? "4 3" : undefined}
              />
            </svg>
            {s.label}
          </span>
        ))}
        <button
          type="button"
          aria-pressed={table}
          onClick={() => setTable(!table)}
          className="text-xs text-fg-tertiary hover:text-fg"
        >
          {table ? t("chrome.chart.chart") : t("chrome.chart.table")}
        </button>
      </figcaption>
      {table ? (
        <div className="max-h-52 overflow-y-auto">
          <table className="w-full text-xs">
            <thead>
              <tr className="text-left text-fg-tertiary">
                <th className="font-medium">{t("chrome.chart.date")}</th>
                {series.map((s) => (
                  <th key={s.label} className="text-right font-medium">
                    {s.label}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {moments.map((moment, i) => (
                <tr key={moment}>
                  <td className="text-fg-secondary">{moment}</td>
                  {series.map((s) => (
                    <td key={s.label} className="text-right tabular-nums">
                      {short(s.values[i] ?? 0)}
                    </td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      ) : (
        <div className="relative" ref={frame}>
          <svg
            viewBox={`0 0 ${W} ${H}`}
            height={H}
            className="block w-full overflow-visible"
            role="img"
            aria-label={`${title}: ${series
              .map((s) => `${s.label} ${short(s.values.at(-1) ?? 0)}`)
              .join(", ")}`}
            onPointerMove={(e) => {
              const box = e.currentTarget.getBoundingClientRect();
              const px = ((e.clientX - box.left) / box.width) * W;
              const i = Math.round(((px - LEFT) / (W - LEFT - 8)) * (length - 1));
              setAt(Math.max(0, i));
            }}
            onPointerLeave={() => setAt(null)}
          >
            <rect width={W} height={H} fill="transparent" />
            {axis.map((v) => (
              <g key={v}>
                <line x1={LEFT} x2={W - 8} y1={y(v)} y2={y(v)} className="stroke-subtle" />
                <text
                  x={LEFT - 6}
                  y={y(v) + 3}
                  textAnchor="end"
                  className="fill-fg-tertiary text-[11px]"
                >
                  {v}
                </text>
              </g>
            ))}
            <text x={LEFT} y={H - 4} className="fill-fg-tertiary text-[11px]">
              {moments[0]}
            </text>
            {moments.length > 1 && length === moments.length && (
              <text x={W - 8} y={H - 4} textAnchor="end" className="fill-fg-tertiary text-[11px]">
                {moments.at(-1)}
              </text>
            )}
            {series.map((s) => (
              <g key={s.label} className={s.color}>
                <polyline
                  points={s.values.map((v, i) => `${x(i)},${y(v)}`).join(" ")}
                  fill="none"
                  stroke="currentColor"
                  strokeWidth="2"
                  strokeLinejoin="round"
                  strokeLinecap="round"
                  strokeDasharray={s.context ? "5 4" : undefined}
                />
                {s.values.length === 1 && (
                  <circle cx={x(0)} cy={y(s.values[0] ?? 0)} r="4" fill="currentColor" />
                )}
              </g>
            ))}
            {place !== null && (
              <g>
                <line
                  x1={x(place)}
                  x2={x(place)}
                  y1={TOP}
                  y2={H - BOTTOM}
                  className="stroke-strong"
                />
                {series.map((s) => (
                  <circle
                    key={s.label}
                    cx={x(place)}
                    cy={y(s.values[place] ?? 0)}
                    r="4"
                    className={`${s.color} fill-current stroke-canvas`}
                    strokeWidth="2"
                  />
                ))}
              </g>
            )}
          </svg>
          {place !== null && (
            <div
              role="status"
              className="pointer-events-none absolute top-0 z-10 rounded-md border border-strong bg-popover px-2 py-1 text-xs shadow-md"
              style={{
                left: `${(x(place) / W) * 100}%`,
                transform: `translateX(${x(place) > W / 2 ? "calc(-100% - 8px)" : "8px"})`,
              }}
            >
              <p className="text-fg-tertiary">{moments[place]}</p>
              {series.map((s) => (
                <p key={s.label} className="flex justify-between gap-3 text-fg">
                  {s.label}
                  <span className="tabular-nums">{short(s.values[place] ?? 0)}</span>
                </p>
              ))}
            </div>
          )}
        </div>
      )}
    </figure>
  );
}

/** The width of the element given the ref, as it changes. */
function useWidth(): [(element: HTMLElement | null) => (() => void) | undefined, number] {
  const [width, setWidth] = useState(600);
  const measure = useCallback((element: HTMLElement | null) => {
    if (!element) return undefined;
    const read = () => element.clientWidth && setWidth(element.clientWidth);
    read();
    // Absent where nothing is laid out, as in the unit tests.
    if (typeof ResizeObserver === "undefined") return undefined;
    const observer = new ResizeObserver(read);
    observer.observe(element);
    return () => observer.disconnect();
  }, []);
  return [measure, width];
}
