/**
 * Asking the agent: the prompt first, then what waits for a decision and the runs. The record of
 * changes and the admin's rules stay in settings.
 */
import { useQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { History } from "lucide-react";
import { useRef, useState } from "react";
import { errorMessage } from "@/api/errors";
import { List } from "@/components/tracklet/page";
import { adminQueries, done, useAdminAction } from "@/features/settings/admin-api";
import { ApprovalCard } from "@/features/settings/agents/approval-card";
import { bounds } from "@/features/settings/agents/limits";
import { RunRow } from "@/features/settings/agents/runs";
import { PageHeader } from "@/features/shell/page-header";
import { useWorkspace } from "@/features/workspace/context";
import { PromptBox } from "./prompt-box";

/** Only what the agent can do today: read an issue or a pull request, and link the two. */
const STARTS = [
  { label: "Link a pull request", prompt: "Link pull request owner/repository#1 to ENG-1" },
  { label: "Read a pull request", prompt: "What does pull request owner/repository#1 change?" },
  { label: "Explain an issue", prompt: "What is ENG-1 about, and what is left to do?" },
];

export function AgentPage() {
  const { slug, id: ws } = useWorkspace();
  const query = useQuery(adminQueries.agents(ws));
  const data = query.data;
  const [prompt, setPrompt] = useState("");
  const box = useRef<HTMLTextAreaElement>(null);
  const start = useAdminAction(ws, (text: string) =>
    done("POST", `/workspaces/${ws}/ai/runs`, { prompt: text }),
  );
  const problem = query.error ?? start.error;

  return (
    <>
      <PageHeader
        crumbs={["Agent"]}
        actions={
          <Link
            to="/$slug/settings/agents"
            params={{ slug }}
            className="flex h-7 items-center gap-1.5 rounded-full px-3 font-medium text-fg-tertiary text-xs hover:bg-row-hover hover:text-fg"
          >
            <History size={14} />
            Changes and rules
          </Link>
        }
      />
      <div className="min-h-0 flex-1 overflow-y-auto">
        <div className="mx-auto flex w-full max-w-[680px] flex-col gap-8 px-4 pt-[14vh] pb-16">
          <h2 className="text-balance text-center font-semibold text-2xl text-fg">
            What should the agent do?
          </h2>
          {data?.runs_unavailable ? (
            <p className="text-center text-fg-tertiary">
              Agent runs are off: {data.runs_unavailable}.
            </p>
          ) : (
            <div className="flex flex-col gap-4">
              <PromptBox
                ref={box}
                value={prompt}
                onChange={setPrompt}
                sending={start.isPending}
                onSend={() => start.mutate(prompt, { onSuccess: () => setPrompt("") })}
                hint={
                  data
                    ? `It acts with your rights and asks before what leaves Tracklet. ${bounds(data.settings.limits)}`
                    : ""
                }
              />
              <ul className="flex flex-wrap justify-center gap-2">
                {STARTS.map((each) => (
                  <li key={each.label}>
                    <button
                      type="button"
                      onClick={() => {
                        setPrompt(each.prompt);
                        box.current?.focus();
                      }}
                      className="h-8 rounded-full bg-control px-3.5 font-medium text-fg-secondary text-xs hover:bg-control-hover hover:text-fg"
                    >
                      {each.label}
                    </button>
                  </li>
                ))}
              </ul>
            </div>
          )}
          {problem && (
            <p role="alert" className="text-center text-danger">
              {errorMessage(problem)}
            </p>
          )}
          {!!data?.approvals.length && (
            <section aria-label="Waiting for approval" className="flex flex-col gap-2">
              <h3 className="font-semibold text-fg">Waiting for approval</h3>
              <List empty="">
                {data.approvals.map((approval) => (
                  <ApprovalCard key={approval.id} approval={approval} batch={data.settings.batch} />
                ))}
              </List>
            </section>
          )}
          {!!data?.runs.length && (
            <section aria-label="Runs" className="flex flex-col gap-2">
              <h3 className="font-semibold text-fg">Runs</h3>
              <List empty="">
                {data.runs.map((run) => (
                  <RunRow key={run.id} run={run} />
                ))}
              </List>
            </section>
          )}
        </div>
      </div>
    </>
  );
}
