/** The bars of a measure split by one property, and cut by a second when asked. */

import type { Insights, IssueGroup } from "@/api/generated";
import { BarList } from "@/components/tracklet/charts/bar-list";
import { short } from "@/components/tracklet/charts/scale";
import { HeadingIcon } from "@/features/issues/heading";
import { t } from "@/i18n";
import { isDuration, type Measure } from "./measures";
import { OTHER, segmentColors } from "./segment-colors";

export function Breakdown({
  title,
  data,
  measure,
}: {
  title: string;
  data: Insights;
  measure: Measure;
}) {
  const days = isDuration(measure);
  const colors = segmentColors(data.segments.map((s) => s.key));
  const names = new Map(data.segments.map((s) => [s.key, s.name]));
  // Segments past the last colour share one entry.
  const legend = data.segments
    .filter((s) => colors.get(s.key) !== OTHER)
    .map((s) => ({ key: s.key, name: s.name, color: colors.get(s.key) ?? OTHER }));
  if (legend.length < data.segments.length) {
    legend.push({ key: "other", name: t("insights.other"), color: OTHER });
  }
  return (
    <BarList
      title={title}
      unit={days ? t("insights.dayUnit") : ""}
      legend={legend}
      bars={data.bars.map((bar) => {
        const parts = bar.parts.map((p) => `${names.get(p.key)} ${short(p.value)}`).join(", ");
        const value = short(bar.value);
        const said = t("insights.barDetail", {
          name: bar.name,
          value: days ? t("insights.days", { count: bar.value, value }) : value,
          count: bar.issues,
        });
        return {
          key: bar.key,
          name: bar.name,
          value: bar.value,
          icon: <HeadingIcon group={asHeading(bar.key, bar.name)} />,
          detail: parts ? t("insights.barParts", { detail: said, parts }) : said,
          parts: bar.parts.map((p) => ({
            key: p.key,
            value: p.value,
            color: colors.get(p.key) ?? OTHER,
          })),
        };
      })}
    />
  );
}

/** A bar's key says what its icon needs: the kind of a status, or an id. */
function asHeading(key: string, name: string): IssueGroup {
  const [prefix, second = ""] = key.split(":");
  const status = prefix === "status";
  return {
    key,
    name,
    kind: status ? Number(second) : undefined,
    value: status || second === "none" ? undefined : second,
    state_ids: [],
    count: 0,
    parts: [],
  };
}
