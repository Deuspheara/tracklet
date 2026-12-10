/**
 * Projects along time. A bar is dragged to move its dates, or by an end to change one; an arrow
 * joins a project to one waiting on it, and is red when the dates break that.
 */

import { Link } from "@tanstack/react-router";
import { type PointerEvent, useState } from "react";
import type { Project } from "@/api/generated";
import { update, useRecords, useWrite } from "@/api/records";
import { Select } from "@/components/tracklet/form";
import { ProjectIcon } from "@/features/avatars/icons";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { formatDay, today } from "@/lib/dates";
import { violated } from "../dependencies";
import { type Dates, type Drag, datesOf, dragged, months, span, ZOOMS, type Zoom } from "./scale";

const ROW = 40;
const HEAD = 32;
const NAMES = 220;

interface Dragging {
  id: string;
  how: Drag;
  from: number;
  by: number;
}

export function Timeline({ projects }: { projects: Project[] }) {
  const { slug } = useWorkspace();
  const [zoom, setZoom] = useState<Zoom>("month");
  const [drag, setDrag] = useState<Dragging | null>(null);
  const dependencies = useRecords("project_dependency");
  const { send } = useWrite();
  const now = today();
  const dated = projects.flatMap((project) => {
    const dates = datesOf(project.start_on, project.target_on);
    return dates ? [{ project, dates }] : [];
  });
  const undated = projects.filter((p) => p.start_on == null && p.target_on == null);
  const { from, days } = span(
    dated.map((d) => d.dates),
    now,
  );
  const px = ZOOMS[zoom];
  const x = (day: number) => (day - from) * px;
  /** What the bar shows: its dates, or where the drag has taken them. */
  const shownDates = (id: string, dates: Dates) =>
    drag?.id === id ? dragged(dates, drag.how, drag.by) : dates;
  const rowOf = new Map(dated.map((d, i) => [d.project.id, i]));
  const arrows = (dependencies.data ?? []).flatMap((d) => {
    const a = dated.find((r) => r.project.id === d.blocker_id);
    const b = dated.find((r) => r.project.id === d.project_id);
    if (!a || !b) return [];
    const before = shownDates(a.project.id, a.dates);
    const after = shownDates(b.project.id, b.dates);
    const x1 = x(before.end + 1);
    const x2 = x(after.start);
    const y = (id: string) => (rowOf.get(id) ?? 0) * ROW + ROW / 2;
    const y1 = y(a.project.id);
    const y2 = y(b.project.id);
    return [
      {
        id: d.id,
        // Judged as drawn, so a drag shows at once whether it mends the dates.
        broken: violated(
          { status: a.project.status, target_on: before.end },
          { start_on: after.start },
        ),
        path: `M ${x1} ${y1} C ${x1 + 24} ${y1}, ${x2 - 24} ${y2}, ${x2} ${y2}`,
        title: t("timeline.blocks", { a: a.project.name, b: b.project.name }),
      },
    ];
  });

  const begin = (id: string, how: Drag) => (event: PointerEvent<HTMLElement>) => {
    event.preventDefault();
    event.stopPropagation();
    event.currentTarget.setPointerCapture(event.pointerId);
    setDrag({ id, how, from: event.clientX, by: 0 });
  };
  const move = (event: PointerEvent) => {
    if (drag) setDrag({ ...drag, by: Math.round((event.clientX - drag.from) / px) });
  };
  const finish = (project: Project, dates: Dates) => () => {
    if (!drag || drag.id !== project.id) return;
    const next = dragged(dates, drag.how, drag.by);
    setDrag(null);
    if (next.start === dates.start && next.end === dates.end) return;
    // A project with one date keeps one, unless an end was pulled out of it.
    const single = drag.how === "move" && (project.start_on == null || project.target_on == null);
    send(
      update("project", project.id, {
        ...(!(single && project.start_on == null) && { start_date: next.start }),
        ...(!(single && project.target_on == null) && { target_date: next.end }),
      }),
    );
  };

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="flex shrink-0 justify-end border-b border-subtle px-4 py-1.5">
        <Select
          aria-label={t("timeline.zoom")}
          className="h-7"
          value={zoom}
          onChange={(e) => setZoom(e.target.value as Zoom)}
        >
          <option value="week">{t("timeline.weeks")}</option>
          <option value="month">{t("timeline.months")}</option>
          <option value="quarter">{t("timeline.quarters")}</option>
        </Select>
      </div>
      <div className="flex min-h-0 flex-1 overflow-y-auto">
        <ul className="shrink-0 border-r border-subtle" style={{ width: NAMES, paddingTop: HEAD }}>
          {dated.map(({ project }) => (
            <li key={project.id} style={{ height: ROW }}>
              <Link
                to="/$slug/project/$id/overview"
                params={{ slug, id: project.id }}
                className="flex h-full items-center gap-2 px-4 hover:bg-row-hover"
              >
                <ProjectIcon project={project} size={14} />
                <span className="truncate font-medium text-fg">{project.name}</span>
              </Link>
            </li>
          ))}
        </ul>
        <section aria-label={t("timeline.label")} className="h-fit min-w-0 flex-1 overflow-x-auto">
          <div className="relative" style={{ width: days * px, height: HEAD + dated.length * ROW }}>
            {months(from, days).map((m) => (
              <div
                key={m.day}
                className="absolute top-0 bottom-0 border-l border-subtle pt-1.5 pl-1.5 text-xs text-fg-tertiary"
                style={{ left: x(m.day) }}
              >
                {m.label}
              </div>
            ))}
            <div
              role="img"
              aria-label={t("timeline.today")}
              className="absolute bottom-0 w-px bg-brand"
              style={{ left: x(now), top: HEAD }}
            />
            <svg
              className="pointer-events-none absolute left-0 overflow-visible"
              style={{ top: HEAD }}
              width={days * px}
              height={dated.length * ROW}
              aria-hidden
            >
              {arrows.map((a) => (
                <path
                  key={a.id}
                  d={a.path}
                  fill="none"
                  strokeWidth={1.5}
                  className={a.broken ? "stroke-danger" : "stroke-fg-quaternary"}
                />
              ))}
            </svg>
            <ul aria-label={t("timeline.dependencies")} className="sr-only">
              {arrows.map((a) => (
                <li key={a.id}>
                  {a.title}
                  {a.broken ? t("timeline.broken") : ""}
                </li>
              ))}
            </ul>
            {dated.map(({ project, dates }, row) => {
              const at = shownDates(project.id, dates);
              const label = t("timeline.span", {
                name: project.name,
                from: formatDay(at.start),
                to: formatDay(at.end),
              });
              return (
                // Dragging is a shortcut: the dates are also set on the project's page.
                <div
                  key={project.id}
                  role="img"
                  aria-label={label}
                  title={label}
                  onPointerDown={begin(project.id, "move")}
                  onPointerMove={move}
                  onPointerUp={finish(project, dates)}
                  className="absolute h-6 cursor-grab touch-none rounded-md border border-strong bg-control-active active:cursor-grabbing"
                  style={{
                    left: x(at.start),
                    width: Math.max(10, (at.end - at.start + 1) * px),
                    top: HEAD + row * ROW + 8,
                    borderLeft: `3px solid ${project.color}`,
                  }}
                >
                  {(["start", "end"] as const).map((end) => (
                    <span
                      key={end}
                      data-end={end}
                      onPointerDown={begin(project.id, end)}
                      className={`absolute top-0 bottom-0 w-2 cursor-ew-resize ${end === "start" ? "-left-1" : "-right-1"}`}
                    />
                  ))}
                </div>
              );
            })}
          </div>
        </section>
      </div>
      {undated.length > 0 && (
        <p className="shrink-0 border-t border-subtle px-4 py-2 text-xs text-fg-tertiary">
          {t("timeline.undated")}{" "}
          {undated.map((p, i) => (
            <span key={p.id}>
              {i > 0 && ", "}
              <Link
                to="/$slug/project/$id/overview"
                params={{ slug, id: p.id }}
                className="text-fg-secondary hover:text-fg"
              >
                {p.name}
              </Link>
            </span>
          ))}
        </p>
      )}
    </div>
  );
}
