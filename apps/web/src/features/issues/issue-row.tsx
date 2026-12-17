/** One 44px issue row. Each property opens its picker; the row opens the issue. */

import { Link, useNavigate, useRouter } from "@tanstack/react-router";
import { CalendarDays, Clock, ListTree } from "lucide-react";
import type { ReactElement } from "react";
import type { IssuePatch, IssueSummary } from "@/api/generated";
import { Avatar, NoAvatar } from "@/components/tracklet/avatar";
import { Dot, Pill } from "@/components/tracklet/pill";
import { PriorityIcon } from "@/components/tracklet/priority-icon";
import { StatusIcon } from "@/components/tracklet/status-icon";
import { ProjectIcon } from "@/features/avatars/icons";
import { useShell } from "@/features/shell/shell-state";
import { useForm } from "@/features/shell/use-form";
import { useLongPress } from "@/features/shell/use-long-press";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { age, formatDate, formatDay, today } from "@/lib/dates";
import type { Props } from "./display/model";
import { EstimatePill } from "./estimate-pill";
import { useIssueOpener } from "./issue-opener";
import { MilestonePill } from "./milestone-pill";
import {
  AssigneePicker,
  LabelPicker,
  PriorityPicker,
  StatusPicker,
} from "./pickers/property-pickers";
import { useHiddenPills } from "./row-overflow";

const ROW_MENUS = ["status", "priority", "assignee", "labels"] as const;
export type RowMenu = (typeof ROW_MENUS)[number];
export const isRowMenu = (name: string): name is RowMenu =>
  (ROW_MENUS as readonly string[]).includes(name);

/** Labels a row spells out before it only counts them. */
const NAMED_LABELS = 2;
const EXTRAS = "flex h-6 items-center justify-end gap-1 *:shrink-0 max-md:hidden";
const GLYPH = "flex size-5 shrink-0 items-center justify-center rounded-full hover:bg-row-hover";

export function IssueRow({
  issue,
  props,
  indent,
  checked,
  selecting,
  onCheck,
  active,
  menu,
  onMenu,
  onHover,
  onChange,
}: {
  issue: IssueSummary;
  /** Which properties are drawn. */
  props: Props;
  /** How many parents are listed above it. */
  indent: number;
  checked: boolean;
  /** Some row is ticked, so every row shows its box. */
  selecting: boolean;
  /** `range` is a Shift-click. */
  onCheck: (range: boolean) => void;
  /** The row the keyboard is on. */
  active: boolean;
  menu: RowMenu | null;
  onMenu: (menu: RowMenu | null) => void;
  onHover: () => void;
  onChange: (patch: IssuePatch) => void;
}) {
  const { slug, lookups } = useWorkspace();
  const navigate = useNavigate();
  const router = useRouter();
  const state = lookups.states.get(issue.state_id);
  const assignee = issue.assignee_id ? lookups.users.get(issue.assignee_id) : undefined;
  const project = issue.project_id ? lookups.projects.get(issue.project_id) : undefined;
  const labels = issue.label_ids.flatMap((id) => lookups.labels.get(id) ?? []);
  const overdue = issue.due_on != null && issue.due_on <= today() && (state?.kind ?? 0) < 3;
  const noLabels = !props.labels || labels.length === 0;
  const to = {
    to: "/$slug/issue/$identifier",
    params: { slug, identifier: issue.identifier },
  } as const;
  // Beside a list (tablets), the issue opens in the pane, and the open one is marked.
  const opener = useIssueOpener();
  const open = opener?.current === issue.identifier;
  const go = () => (opener ? opener.open(issue.identifier) : void navigate(to));
  // A finger held on a row puts the cursor on it and opens the command menu, as a right click
  // would; only on tablets.
  const { openPalette } = useShell();
  const press = useLongPress(() => {
    onHover();
    openPalette();
  }, useForm() === "tablet");
  const menuProps = (name: RowMenu) => ({
    open: menu === name,
    onOpenChange: (open: boolean) => onMenu(open ? name : null),
  });

  // In the order drawn; what has nothing to show is left out.
  const pills = [
    <LabelPicker
      key="labels"
      teamId={issue.team_id}
      value={issue.label_ids}
      onChange={(label_ids) => onChange({ label_ids })}
      {...menuProps("labels")}
      trigger={
        // Always there to anchor the menu; it shows the labels when there are some. Without
        // any it takes no room and is passed over: the menu opens from the keyboard (L).
        <button
          type="button"
          aria-label={t("row.labels", { identifier: issue.identifier })}
          aria-hidden={noLabels || undefined}
          tabIndex={noLabels ? -1 : undefined}
          className={`flex min-w-0 gap-1 rounded-full ${noLabels ? "pointer-events-none w-0 overflow-hidden" : ""}`}
        >
          {labels.length > NAMED_LABELS ? (
            <Pill lead={labels.slice(0, 3).map((l) => <Dot key={l.id} color={l.color} />)}>
              {labels.length}
            </Pill>
          ) : (
            labels.map((l) => (
              <Pill key={l.id} lead={<Dot color={l.color} />} className="max-w-32">
                {l.name}
              </Pill>
            ))
          )}
        </button>
      }
    />,
    props.project && project && (
      <Pill key="project" lead={<ProjectIcon project={project} size={14} />} className="max-w-40">
        {project.name}
      </Pill>
    ),
    props.milestone && issue.milestone_id && (
      <MilestonePill key="milestone" id={issue.milestone_id} />
    ),
    issue.estimate != null && (
      <EstimatePill key="estimate" teamId={issue.team_id} value={issue.estimate} />
    ),
    issue.sub_issues.total > 0 && (
      <Pill key="sub" lead={<ListTree size={14} />}>
        {issue.sub_issues.done}/{issue.sub_issues.total}
      </Pill>
    ),
    props.due && issue.due_on != null && (
      <Pill key="due" lead={<CalendarDays size={14} className={overdue ? "text-danger" : ""} />}>
        {formatDay(issue.due_on)}
      </Pill>
    ),
    props.time_in_status && (
      <Pill key="time" lead={<Clock size={14} />}>
        {age(issue.state_since)}
      </Pill>
    ),
  ].filter(Boolean);
  const last = pills.pop();
  const named = labels.map((l) => l.name).join("\n");
  const { box, hidden } = useHiddenPills(
    [named, project?.name, ...pills.map((pill) => (pill as ReactElement).key)].join("\n"),
  );
  const more = hidden.join(", ");

  return (
    // The title is the link for keyboards and screen readers; clicking elsewhere on the row is a
    // shortcut to it.
    // biome-ignore lint/a11y/useKeyWithClickEvents: Enter is bound by the list
    // biome-ignore lint/a11y/noStaticElementInteractions: see above
    <div
      data-issue-row=""
      data-active={active || undefined}
      data-checked={checked || undefined}
      data-issue-open={open || undefined}
      aria-current={open || undefined}
      onMouseMove={onHover}
      // The issue is fetched on the way down, so it is there about when the click lands.
      onMouseDown={(e) => e.button === 0 && !opener && void router.preloadRoute(to)}
      {...press.handlers}
      onClick={(e) => {
        if (press.swallowClick()) return;
        if ((e.target as Element).closest("a, button, input, label")) return;
        if (e.shiftKey || e.metaKey || e.ctrlKey) onCheck(e.shiftKey);
        else go();
      }}
      className={`group relative flex h-full cursor-pointer items-center pr-(--size-row-pad-r) pl-(--size-row-pad-l) row-band max-sm:pl-3`}
    >
      <label
        className={`absolute top-0 left-3.5 flex h-full w-6 cursor-pointer items-center justify-center group-hover:opacity-100 max-sm:hidden ${checked || selecting ? "" : "opacity-0 focus-within:opacity-100"}`}
      >
        <input
          type="checkbox"
          aria-label={t("row.select", { identifier: issue.identifier })}
          checked={checked}
          onChange={(e) => onCheck((e.nativeEvent as MouseEvent).shiftKey)}
          className="size-3.5 accent-brand"
        />
      </label>
      {indent > 0 && <span className="shrink-0" style={{ width: indent * 24 }} aria-hidden />}
      {props.priority && (
        <PriorityPicker
          value={issue.priority}
          onChange={(priority) => onChange({ priority })}
          {...menuProps("priority")}
          trigger={
            <button
              type="button"
              aria-label={t("row.priority", { identifier: issue.identifier })}
              className={`${GLYPH} -mx-[3px]`}
            >
              <PriorityIcon priority={issue.priority} />
            </button>
          }
        />
      )}
      {props.id && (
        <span className="ml-2.5 min-w-[58px] shrink-0 whitespace-nowrap font-mono text-xs text-fg-meta max-sm:hidden">
          {issue.identifier}
        </span>
      )}
      {props.status && (
        <StatusPicker
          teamId={issue.team_id}
          value={issue.state_id}
          onChange={(state_id) => onChange({ state_id })}
          {...menuProps("status")}
          trigger={
            <button
              type="button"
              aria-label={t("row.status", {
                identifier: issue.identifier,
                name: state?.name ?? "",
              })}
              className={`${GLYPH} ml-1.5`}
            >
              <StatusIcon kind={state?.kind ?? 1} />
            </button>
          }
        />
      )}
      {/* The title comes first. The last pill keeps its place; the others only get what the
          whole title leaves over, and one that no longer fits wraps out of sight. */}
      <Link
        {...to}
        onClick={(e) => {
          if (press.swallowClick()) e.preventDefault();
          else if (opener && !(e.metaKey || e.ctrlKey || e.shiftKey)) {
            e.preventDefault();
            opener.open(issue.identifier);
          }
        }}
        className="ml-1.5 min-w-0 truncate font-medium text-fg"
      >
        {issue.title}
      </Link>
      <div
        ref={box}
        data-row-extras=""
        className={`${EXTRAS} ml-3 min-w-0 grow basis-0 flex-wrap overflow-hidden`}
      >
        {/* Holds the first line, so that even the first pill wraps whole instead of being cut. */}
        <span className="h-6 w-0" aria-hidden />
        {pills.map((pill) => {
          const { key } = pill as ReactElement;
          return (
            <span
              key={key}
              data-pill=""
              data-names={key === "labels" ? named : undefined}
              className="flex"
            >
              {pill}
            </span>
          );
        })}
      </div>
      {/* Never hidden without a word: how many are out of sight, and which. */}
      {hidden.length > 0 && (
        <div data-row-extras="" data-row-more="" className={`${EXTRAS} ml-1 shrink-0`}>
          <span role="img" aria-label={more} title={more}>
            <Pill>+{hidden.length}</Pill>
          </span>
        </div>
      )}
      {last && (
        <div data-row-extras="" className={`${EXTRAS} ml-1 shrink-0`}>
          {last}
        </div>
      )}
      {props.updated && <When label={t("display.updated")} at={issue.updated_at} />}
      {props.created && <When label={t("display.created")} at={issue.created_at} />}
      {props.assignee && (
        <AssigneePicker
          value={issue.assignee_id ?? null}
          onChange={(assignee_id) => onChange({ assignee_id })}
          {...menuProps("assignee")}
          trigger={
            <button
              type="button"
              aria-label={t("row.assignee", {
                identifier: issue.identifier,
                name: assignee?.name ?? t("common.none"),
              })}
              className="ui-button ml-2.5 flex shrink-0 items-center justify-center rounded-full"
            >
              {assignee ? <Avatar name={assignee.name} agent={assignee.is_agent} /> : <NoAvatar />}
            </button>
          }
        />
      )}
    </div>
  );
}

function When({ label, at }: { label: string; at: number }) {
  return (
    <time
      title={label}
      dateTime={new Date(at).toISOString()}
      className="ml-3 w-14 shrink-0 whitespace-nowrap text-right text-xs text-fg-meta"
    >
      {formatDate(at)}
    </time>
  );
}
