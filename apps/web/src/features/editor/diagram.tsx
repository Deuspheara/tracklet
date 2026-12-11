/** A flowchart written in Mermaid, laid out by the server as the desktop lays it out. */

import { useQuery } from "@tanstack/react-query";
import { useDeferredValue } from "react";
import { layoutDiagram } from "@/api/generated";
import { t } from "@/i18n";

/** What the desktop draws; anything else stays as its code. */
export const isFlowchart = (source: string) => /^\s*(graph|flowchart)\s/.test(source);

export function Diagram({ source }: { source: string }) {
  const asked = useDeferredValue(source);
  const query = useQuery({
    queryKey: ["diagram", asked],
    queryFn: async () =>
      (await layoutDiagram({ body: { source: asked }, throwOnError: true })).data,
    staleTime: Number.POSITIVE_INFINITY,
    retry: false,
    // What cannot be drawn is said under the code, not announced.
    meta: { quiet: true },
  });
  if (query.error) {
    return (
      <p className="text-xs text-fg-tertiary">
        {t("editor.notDrawn", { why: query.error.message })}
      </p>
    );
  }
  const chart = query.data;
  if (!chart) return null;
  return (
    <svg
      role="img"
      aria-label={t("editor.diagram", { labels: chart.boxes.map((b) => b.label).join(", ") })}
      viewBox={`-2 -2 ${chart.width + 4} ${chart.height + 4}`}
      width={chart.width + 4}
      className="max-w-full text-[13px]"
    >
      <defs>
        <marker
          id="arrow"
          viewBox="0 0 8 8"
          refX="7"
          refY="4"
          markerWidth="7"
          markerHeight="7"
          orient="auto"
        >
          <path d="M0 0 8 4 0 8z" className="fill-fg-tertiary" />
        </marker>
      </defs>
      {chart.lines.map((line) => {
        const middle = line.points[Math.floor(line.points.length / 2)] ?? [0, 0];
        const before = line.points[Math.floor(line.points.length / 2) - 1] ?? middle;
        return (
          <g key={JSON.stringify(line.points)}>
            <polyline
              points={line.points.map((p) => p.join(",")).join(" ")}
              fill="none"
              className="stroke-fg-tertiary"
              markerEnd={line.arrow ? "url(#arrow)" : undefined}
            />
            {line.label && (
              <text
                x={((before[0] ?? 0) + (middle[0] ?? 0)) / 2}
                y={((before[1] ?? 0) + (middle[1] ?? 0)) / 2 - 3}
                textAnchor="middle"
                className="fill-fg-secondary"
              >
                {line.label}
              </text>
            )}
          </g>
        );
      })}
      {chart.boxes.map((box) => (
        <g key={`${box.x},${box.y}`}>
          {box.shape === "choice" ? (
            <polygon
              points={`${box.x + box.w / 2},${box.y} ${box.x + box.w},${box.y + box.h / 2} ${box.x + box.w / 2},${box.y + box.h} ${box.x},${box.y + box.h / 2}`}
              className="fill-raised stroke-strong"
            />
          ) : (
            <rect
              x={box.x}
              y={box.y}
              width={box.w}
              height={box.h}
              rx={box.shape === "round" ? box.h / 2 : 6}
              className="fill-raised stroke-strong"
            />
          )}
          <text
            x={box.x + box.w / 2}
            y={box.y + box.h / 2}
            textAnchor="middle"
            dominantBaseline="central"
            className="fill-fg"
          >
            {box.label}
          </text>
        </g>
      ))}
    </svg>
  );
}
