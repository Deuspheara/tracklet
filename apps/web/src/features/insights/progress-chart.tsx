/** How a cycle or a project has gone, day by day. */

import { useQuery } from "@tanstack/react-query";
import { getProgressOptions } from "@/api/generated/@tanstack/react-query.gen";
import { LineChart } from "@/components/tracklet/charts/line-chart";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { formatDay } from "@/lib/dates";

export function ProgressChart({ about }: { about: { cycle: string } | { project: string } }) {
  const { id: ws } = useWorkspace();
  const query = useQuery(getProgressOptions({ path: { ws }, query: about }));
  const history = query.data;
  if (!history) return null;
  if (history.days.length === 0) {
    return <p className="text-xs text-fg-tertiary">{t("insights.startsFirstDay")}</p>;
  }
  return (
    <LineChart
      title={t("insights.progress")}
      moments={history.days.map((d) => formatDay(d.day))}
      // A period still running leaves room for the days ahead.
      length={Math.max(history.days.length, history.ends_on - (history.days[0]?.day ?? 0) + 1)}
      series={[
        {
          label: t("insights.scope"),
          color: "text-fg-tertiary",
          context: true,
          values: history.days.map((d) => d.scope),
        },
        {
          label: t("insights.started"),
          color: "text-chart-2",
          values: history.days.map((d) => d.started),
        },
        {
          label: t("insights.completed"),
          color: "text-chart-1",
          values: history.days.map((d) => d.completed),
        },
      ]}
    />
  );
}
