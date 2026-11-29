/** The rail beside a cycle: how far it is, how it has gone and who carries it. */
import { useQuery } from "@tanstack/react-query";
import type { Cycle } from "@/api/generated";
import { getInsightsOptions } from "@/api/generated/@tanstack/react-query.gen";
import { put, useWrite } from "@/api/records";
import { Avatar, NoAvatar } from "@/components/tracklet/avatar";
import { EditableText } from "@/components/tracklet/form";
import { ProgressBar, ProgressRing } from "@/components/tracklet/progress";
import { ProgressChart } from "@/features/insights/progress-chart";
import { percent } from "@/features/projects/status";
import { useWorkspace } from "@/features/workspace/context";
import { shares } from "./shares";

export function CyclePanel({ cycle, capacity }: { cycle: Cycle; capacity: string | null }) {
  const { done, total } = cycle.progress;
  const { send } = useWrite();
  return (
    <aside
      aria-label="Cycle progress"
      // In a narrow window it lies over the list, once asked for.
      className="flex w-[300px] shrink-0 flex-col gap-4 overflow-y-auto border-l border-subtle p-4 max-lg:absolute max-lg:inset-y-0 max-lg:right-0 max-lg:z-20 max-lg:bg-canvas max-lg:shadow-xl"
    >
      <EditableText
        aria-label="Cycle description"
        placeholder="What is this cycle for?"
        required={false}
        className="border-transparent px-0"
        value={cycle.description}
        onSave={(description) => send(put("cycle_note", { cycle_id: cycle.id, description }))}
      />
      <div className="flex items-center gap-4">
        <ProgressRing percent={percent(done, total)} />
        <span className="text-heading font-semibold text-fg">{percent(done, total)}%</span>
      </div>
      <p className="text-fg-tertiary">
        {done} of {total} done · {cycle.started} in progress
      </p>
      {capacity && <p className="text-xs text-fg-tertiary">{capacity}</p>}
      <ProgressChart about={{ cycle: cycle.id }} />
      <Assignees cycle={cycle} />
    </aside>
  );
}

function Assignees({ cycle }: { cycle: Cycle }) {
  const { id: ws, lookups } = useWorkspace();
  const query = useQuery(
    getInsightsOptions({
      path: { ws },
      query: { team: cycle.team_id, cycle: cycle.id, by: "Assignee", segment: "Status" },
    }),
  );
  const people = shares(query.data?.bars ?? []);
  if (people.length === 0) return null;
  return (
    <section aria-label="Assignees">
      <h2 className="mb-1 font-medium text-fg">Assignees</h2>
      <ul>
        {people.map(({ key, name, done, total }) => {
          const user = lookups.users.get(key.split(":")[1] ?? "");
          return (
            <li key={key} className="flex h-9 items-center gap-2.5">
              {user ? <Avatar name={user.name} agent={user.is_agent} size={18} /> : <NoAvatar />}
              <span className="min-w-0 flex-1 truncate text-fg">{name}</span>
              <ProgressBar percent={percent(done, total)} bare />
              <span className="w-10 text-right text-xs text-fg-tertiary tabular-nums">
                {done}/{total}
              </span>
            </li>
          );
        })}
      </ul>
    </section>
  );
}
