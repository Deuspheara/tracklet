/** Figures about the issues the list shows, beside it. */

import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { X } from "lucide-react";
import { useState } from "react";
import { getInsightsOptions } from "@/api/generated/@tanstack/react-query.gen";
import { short } from "@/components/tracklet/charts/scale";
import { Select } from "@/components/tracklet/form";
import { IconButton } from "@/components/tracklet/icon-button";
import { GROUPING_NAMES, type Grouping } from "@/features/issues/display/model";
import type { IssueFilters } from "@/features/issues/queries";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { Breakdown } from "./breakdown";
import { isDuration, MEASURES, type Measure, measureName, SPLITS } from "./measures";
import { TrendChart } from "./trend-chart";

export function InsightsPanel({
  filters,
  onClose,
}: {
  /** What the list filters on; the figures are about the same issues. */
  filters: IssueFilters;
  onClose: () => void;
}) {
  const { id: ws } = useWorkspace();
  const [measure, setMeasure] = useState<Measure>("count");
  const [by, setBy] = useState<Grouping>("Status");
  const [segment, setSegment] = useState<Grouping | "">("");
  const days = isDuration(measure);
  // Medians do not stack, and a split by what the bars already show says nothing.
  const stacked = days || segment === by ? "" : segment;
  const query = useQuery({
    ...getInsightsOptions({
      path: { ws },
      query: { ...filters, measure, by, segment: stacked || undefined },
    }),
    placeholderData: keepPreviousData,
  });
  const data = query.data;
  const name = measureName(measure);

  return (
    <aside
      aria-label={t("insights.title")}
      className="flex w-[360px] shrink-0 flex-col gap-4 overflow-y-auto border-l border-subtle p-4 max-md:absolute max-md:inset-y-0 max-md:right-0 max-md:z-20 max-md:bg-canvas"
    >
      <header className="flex items-center justify-between">
        <h2 className="font-medium text-fg">{t("insights.title")}</h2>
        <IconButton label={t("insights.close")} onClick={onClose}>
          <X size={15} />
        </IconButton>
      </header>
      <div className="flex gap-2">
        <Select
          aria-label={t("insights.measure")}
          className="h-7 flex-1"
          value={measure}
          onChange={(e) => setMeasure(e.target.value as Measure)}
        >
          {MEASURES.map(([id, label]) => (
            <option key={id} value={id}>
              {label}
            </option>
          ))}
        </Select>
        <Select
          aria-label={t("insights.splitBy")}
          className="h-7 flex-1"
          value={by}
          onChange={(e) => setBy(e.target.value as Grouping)}
        >
          {SPLITS.map((g) => (
            <option key={g} value={g}>
              {t("insights.by", { dimension: GROUPING_NAMES[g].toLowerCase() })}
            </option>
          ))}
        </Select>
      </div>
      {!days && (
        <Select
          aria-label={t("insights.stackBy")}
          className="h-7"
          value={stacked}
          onChange={(e) => setSegment(e.target.value as Grouping | "")}
        >
          <option value="">{t("insights.notStacked")}</option>
          {SPLITS.filter((g) => g !== by).map((g) => (
            <option key={g} value={g}>
              {t("insights.stackedBy", { dimension: GROUPING_NAMES[g].toLowerCase() })}
            </option>
          ))}
        </Select>
      )}
      {data && (
        <>
          <p>
            <span className="block text-heading font-semibold text-fg">
              {days
                ? t("insights.days", { count: data.value, value: short(data.value) })
                : short(data.value)}
            </span>
            <span className="text-xs text-fg-tertiary">
              {t("insights.figure", {
                name: days ? t("insights.median", { measure: name.toLowerCase() }) : name,
                count: data.issues,
              })}
            </span>
          </p>
          <Breakdown
            title={t("insights.measureBy", {
              measure: name,
              dimension: GROUPING_NAMES[by].toLowerCase(),
            })}
            data={data}
            measure={measure}
          />
          <TrendChart data={data} />
        </>
      )}
    </aside>
  );
}
