/** One chart of a dashboard: the selects that say what it counts and how, and the drawing. */

import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { MoreHorizontal } from "lucide-react";
import type { ReactNode } from "react";
import type { Insights } from "@/api/generated";
import { getInsightsOptions } from "@/api/generated/@tanstack/react-query.gen";
import { short } from "@/components/tracklet/charts/scale";
import { Select } from "@/components/tracklet/form";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { Breakdown } from "@/features/insights/breakdown";
import { isDuration, MEASURES, type Measure, measureName } from "@/features/insights/measures";
import { TrendChart } from "@/features/insights/trend-chart";
import { GROUPING_NAMES } from "@/features/issues/display/model";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import {
  DIMENSIONS,
  type Dimension,
  GROUPING_OF,
  KINDS,
  scopeOfValue,
  scopeValue,
  type Tile,
} from "./tiles";
import { useScopes } from "./use-scope";

const dimensionName = (d: Dimension) => GROUPING_NAMES[GROUPING_OF[d]].toLowerCase();

type CardActions = {
  /** A change is on its way: another would overwrite it. */
  busy: boolean;
  /** Absent at that end of the dashboard. */
  onMove: { earlier?: () => void; later?: () => void };
  onRemove: () => void;
};

/** The drawing of each kind of chart. A new kind is one more entry. */
const DRAWINGS: Record<
  Tile["kind"],
  (chart: { data: Insights; tile: Tile; title: string }) => ReactNode
> = {
  columns: ({ data, tile, title }) => (
    <Breakdown title={title} data={data} measure={tile.measure} />
  ),
  trend: ({ data }) => <TrendChart data={data} />,
  number: ({ data, tile }) => {
    const days = isDuration(tile.measure);
    return (
      <p className="flex h-52 flex-col items-center justify-center">
        <span className="text-4xl font-semibold text-fg">
          {days
            ? t("insights.days", { count: data.value, value: short(data.value) })
            : short(data.value)}
        </span>
        <span className="text-xs text-fg-tertiary">
          {days ? t("dashboards.medianDone") : t("dashboards.issueCount", { count: data.issues })}
        </span>
      </p>
    );
  },
};

function Card({
  title,
  busy,
  onMove,
  onRemove,
  children,
}: CardActions & { title: string; children: ReactNode }) {
  return (
    <section
      aria-label={title}
      className="flex min-w-0 flex-col gap-3 rounded-lg border border-subtle bg-raised p-4"
    >
      <header className="flex items-center gap-2">
        <h2 className="min-w-0 flex-1 truncate font-semibold text-fg">{title}</h2>
        <DropdownMenu>
          <DropdownMenuTrigger
            aria-label={t("dashboards.chartActions")}
            className="ui-button flex size-7 items-center justify-center rounded-full text-fg-tertiary hover:bg-row-hover hover:text-fg"
          >
            <MoreHorizontal size={16} />
          </DropdownMenuTrigger>
          <DropdownMenuContent align="end" className="w-44">
            <DropdownMenuItem disabled={busy || !onMove.earlier} onClick={onMove.earlier}>
              {t("dashboards.moveEarlier")}
            </DropdownMenuItem>
            <DropdownMenuItem disabled={busy || !onMove.later} onClick={onMove.later}>
              {t("dashboards.moveLater")}
            </DropdownMenuItem>
            <DropdownMenuItem variant="destructive" disabled={busy} onClick={onRemove}>
              {t("dashboards.removeChart")}
            </DropdownMenuItem>
          </DropdownMenuContent>
        </DropdownMenu>
      </header>
      {children}
    </section>
  );
}

/** A chart a newer version wrote: it keeps its place and can be moved or removed. */
export function UnknownTileCard(actions: CardActions) {
  return (
    <Card title={t("dashboards.needsUpdate")} {...actions}>
      <p className="m-auto flex min-h-52 max-w-xs items-center text-center text-xs text-fg-tertiary">
        {t("dashboards.needsUpdateNote")}
      </p>
    </Card>
  );
}

export function TileCard({
  tile,
  onChange,
  ...actions
}: CardActions & { tile: Tile; onChange: (next: Tile) => void }) {
  const { busy } = actions;
  const { id: ws } = useWorkspace();
  const scopes = useScopes();
  const counted = scopes.query(tile.scope);
  const days = isDuration(tile.measure);
  const segment =
    tile.kind === "columns" && !days && tile.segment !== tile.slice ? tile.segment : null;
  const what = {
    columns: t("insights.measureBy", {
      measure: measureName(tile.measure),
      dimension: dimensionName(tile.slice),
    }),
    trend: t("insights.createdAndCompleted"),
    number: measureName(tile.measure),
  }[tile.kind];
  const title = `${what} · ${scopes.name(tile.scope)}`;
  const query = useQuery({
    ...getInsightsOptions({
      path: { ws },
      query: {
        ...counted,
        measure: tile.measure,
        by: GROUPING_OF[tile.slice],
        segment: segment ? GROUPING_OF[segment] : undefined,
      },
    }),
    enabled: counted !== null,
    placeholderData: keepPreviousData,
  });
  const data = counted ? query.data : undefined;
  const select = "h-7 text-xs";

  const Drawing = DRAWINGS[tile.kind];

  return (
    <Card title={title} {...actions}>
      <div className="flex flex-wrap gap-1.5">
        <Select
          aria-label={t("dashboards.chart")}
          className={select}
          disabled={busy}
          value={tile.kind}
          onChange={(e) => onChange({ ...tile, kind: e.target.value as Tile["kind"] })}
        >
          {KINDS.map(([id, label]) => (
            <option key={id} value={id}>
              {label}
            </option>
          ))}
        </Select>
        <Select
          aria-label={t("dashboards.counted")}
          className={`${select} max-w-48`}
          disabled={busy}
          value={scopeValue(tile.scope)}
          onChange={(e) => onChange({ ...tile, scope: scopeOfValue(e.target.value) })}
        >
          <option value="all">{t("dashboards.allIssues")}</option>
          {(
            [
              ["team", t("dashboards.teams")],
              ["project", t("dashboards.projects")],
              ["view", t("dashboards.views")],
            ] as const
          ).map(([of, label]) => (
            <optgroup key={of} label={label}>
              {scopes.choices[of].map((c) => (
                <option key={c.id} value={`${of}:${c.id}`}>
                  {c.name}
                </option>
              ))}
            </optgroup>
          ))}
        </Select>
        {tile.kind !== "trend" && (
          <Select
            aria-label={t("insights.measure")}
            className={select}
            disabled={busy}
            value={tile.measure}
            onChange={(e) => onChange({ ...tile, measure: e.target.value as Measure })}
          >
            {MEASURES.map(([id, label]) => (
              <option key={id} value={id}>
                {label}
              </option>
            ))}
          </Select>
        )}
        {tile.kind === "columns" && (
          <Select
            aria-label={t("insights.splitBy")}
            className={select}
            disabled={busy}
            value={tile.slice}
            onChange={(e) => onChange({ ...tile, slice: e.target.value as Dimension })}
          >
            {DIMENSIONS.map((d) => (
              <option key={d} value={d}>
                {t("insights.by", { dimension: dimensionName(d) })}
              </option>
            ))}
          </Select>
        )}
        {tile.kind === "columns" && !days && (
          <Select
            aria-label={t("insights.stackBy")}
            className={select}
            disabled={busy}
            value={segment ?? ""}
            onChange={(e) =>
              onChange({ ...tile, segment: (e.target.value || null) as Dimension | null })
            }
          >
            <option value="">{t("insights.notStacked")}</option>
            {DIMENSIONS.filter((d) => d !== tile.slice).map((d) => (
              <option key={d} value={d}>
                {t("insights.stackedBy", { dimension: dimensionName(d) })}
              </option>
            ))}
          </Select>
        )}
      </div>
      <div className="max-h-72 min-h-52 overflow-y-auto">
        {!data || data.issues === 0 ? (
          <p className="flex h-52 items-center justify-center text-xs text-fg-tertiary">
            {query.isFetching || scopes.loading
              ? t("dashboards.counting")
              : t("dashboards.nothing")}
          </p>
        ) : (
          <Drawing data={data} tile={tile} title={what} />
        )}
      </div>
    </Card>
  );
}
