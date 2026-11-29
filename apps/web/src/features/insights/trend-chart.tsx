/** What was created and completed, period by period. */
import type { Insights } from "@/api/generated";
import { LineChart } from "@/components/tracklet/charts/line-chart";
import { formatDay } from "@/lib/dates";

export function TrendChart({ data }: { data: Insights }) {
  return (
    <LineChart
      title="Created and completed"
      moments={data.trend.map((p) =>
        data.period === "week" ? `Week of ${formatDay(p.start)}` : formatDay(p.start),
      )}
      series={[
        { label: "Created", color: "text-chart-2", values: data.trend.map((p) => p.created) },
        { label: "Completed", color: "text-chart-1", values: data.trend.map((p) => p.completed) },
      ]}
    />
  );
}
