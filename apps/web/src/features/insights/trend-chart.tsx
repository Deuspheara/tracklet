/** What was created and completed, period by period. */

import type { Insights } from "@/api/generated";
import { LineChart } from "@/components/tracklet/charts/line-chart";
import { t } from "@/i18n";
import { formatDay } from "@/lib/dates";

export function TrendChart({ data }: { data: Insights }) {
  return (
    <LineChart
      title={t("insights.createdAndCompleted")}
      moments={data.trend.map((p) =>
        data.period === "week"
          ? t("insights.weekOf", { date: formatDay(p.start) })
          : formatDay(p.start),
      )}
      series={[
        {
          label: t("insights.created"),
          color: "text-chart-2",
          values: data.trend.map((p) => p.created),
        },
        {
          label: t("insights.completed"),
          color: "text-chart-1",
          values: data.trend.map((p) => p.completed),
        },
      ]}
    />
  );
}
