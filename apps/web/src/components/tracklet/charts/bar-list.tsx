/** One measure over named things: a row each, its bar and its figure. */

import type { ReactNode } from "react";
import { t } from "@/i18n";
import { short } from "./scale";

export interface BarPart {
  key: string;
  value: number;
  /** A background colour class. */
  color: string;
}

export interface Bar {
  key: string;
  name: string;
  value: number;
  icon?: ReactNode;
  /** Said when the row is hovered or focused. */
  detail: string;
  /** The bar cut into parts; one bar of the first series colour without. */
  parts?: BarPart[];
}

export interface LegendEntry {
  key: string;
  name: string;
  color: string;
}

export function BarList({
  title,
  bars,
  unit = "",
  legend,
}: {
  title: string;
  bars: Bar[];
  unit?: string;
  /** What the colours of the parts stand for. */
  legend?: LegendEntry[];
}) {
  // A bar of parts is as long as their sum: with labels, an issue counts in several.
  const length = (b: Bar) => (b.parts?.length ? b.parts.reduce((n, p) => n + p.value, 0) : b.value);
  const most = Math.max(0, ...bars.map(length));
  return (
    <div className="flex flex-col gap-2">
      {legend && legend.length > 0 && (
        <ul aria-label={t("chrome.chart.legend")} className="flex flex-wrap gap-x-3 gap-y-1">
          {legend.map((entry) => (
            <li key={entry.key} className="flex items-center gap-1.5 text-xs text-fg-secondary">
              <span className={`size-2.5 rounded-sm ${entry.color}`} aria-hidden />
              {entry.name}
            </li>
          ))}
        </ul>
      )}
      <table className="w-full table-fixed border-separate border-spacing-y-0.5">
        <caption className="sr-only">{title}</caption>
        <tbody>
          {bars.map((bar) => {
            const parts = bar.parts?.length
              ? bar.parts.filter((p) => p.value > 0)
              : [{ key: bar.key, value: bar.value, color: "bg-chart-1" }];
            return (
              <tr key={bar.key} title={bar.detail} className="hover:bg-row-hover">
                <th scope="row" className="w-2/5 py-1 pr-2 text-left font-normal text-fg-secondary">
                  <span className="flex items-center gap-2">
                    {bar.icon && (
                      <span className="flex shrink-0" aria-hidden>
                        {bar.icon}
                      </span>
                    )}
                    <span className="truncate">{bar.name}</span>
                  </span>
                </th>
                <td className="py-1">
                  <span
                    className="flex h-3 gap-0.5 overflow-hidden rounded-r-[4px]"
                    style={{
                      width: `${most ? (length(bar) / most) * 100 : 0}%`,
                      // However small beside the longest, every part and the gaps between show.
                      minWidth: length(bar) > 0 ? parts.length * 4 - 2 : 0,
                    }}
                    aria-hidden
                  >
                    {parts.map((part) => (
                      <span
                        key={part.key}
                        className={`min-w-0.5 ${part.color}`}
                        style={{ flex: `${part.value} 1 0%` }}
                      />
                    ))}
                  </span>
                  {/* The parts in words, for whoever cannot see the colours. */}
                  {bar.parts?.length ? <span className="sr-only">{bar.detail}</span> : null}
                </td>
                <td className="w-14 py-1 text-right tabular-nums text-fg">
                  {short(bar.value)}
                  {unit}
                </td>
              </tr>
            );
          })}
        </tbody>
      </table>
    </div>
  );
}
