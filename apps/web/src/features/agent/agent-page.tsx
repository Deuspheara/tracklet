/**
 * Chatting with the agent: the chats, the open one and the box to write in. The record of
 * changes and the admin's rules stay in settings.
 */
import { useQuery } from "@tanstack/react-query";
import { Link, useNavigate } from "@tanstack/react-router";
import { History as Changes, SquarePen } from "lucide-react";
import { useRef, useState } from "react";
import { errorMessage } from "@/api/errors";
import { bounds } from "@/features/settings/agents/limits";
import { PageHeader } from "@/features/shell/page-header";
import { useWorkspace } from "@/features/workspace/context";
import { agentQueries, isGoing, useSend, useStop } from "./api";
import { Conversation } from "./conversation";
import { History, HistoryMenu } from "./history";
import { PromptBox } from "./prompt-box";

const STARTS = [
  { label: "What's next?", prompt: "What should be done next? Look at what is open and urgent." },
  { label: "Summarise a project", prompt: "Summarise where each project stands." },
  { label: "File an issue", prompt: "Create an issue: " },
  { label: "Link a pull request", prompt: "Link pull request owner/repository#1 to ENG-1" },
];

const ACTION =
  "flex h-7 items-center gap-1.5 rounded-full px-3 font-medium text-fg-tertiary text-xs hover:bg-row-hover hover:text-fg";

export function AgentPage({ chat }: { chat?: string }) {
  const { slug, id: ws } = useWorkspace();
  const navigate = useNavigate();
  const listed = useQuery(agentQueries.chats(ws));
  const open = useQuery({ ...agentQueries.chat(ws, chat ?? ""), enabled: !!chat });
  const [draft, setDraft] = useState("");
  const box = useRef<HTMLTextAreaElement>(null);
  const send = useSend(ws);
  const stop = useStop(ws);

  const last = chat ? open.data?.turns.at(-1) : undefined;
  const going = isGoing(last?.status) ? last : undefined;
  const unavailable = listed.data?.unavailable;
  const problem = listed.error ?? send.error ?? stop.error;
  const title = chat ? listed.data?.chats.find((c) => c.id === chat)?.title : undefined;
  const rules = listed.data ? bounds(listed.data.limits) : "";

  const composer = (
    <PromptBox
      ref={box}
      value={draft}
      onChange={setDraft}
      sending={send.isPending}
      onStop={going ? () => stop.mutate(going.id) : undefined}
      placeholder={chat ? "Reply…" : "Ask about your work, or ask for a change"}
      hint={`It acts with your rights. What it removes or sends outside waits for you. ${rules}`}
      onSend={() =>
        send.mutate(
          { prompt: draft, chat },
          {
            onSuccess: (started) => {
              setDraft("");
              void navigate({
                to: "/$slug/agent",
                params: { slug },
                search: { chat: started.chat },
              });
            },
          },
        )
      }
    />
  );

  return (
    <>
      <PageHeader
        crumbs={title ? ["Agent", title] : ["Agent"]}
        actions={
          <>
            <HistoryMenu chats={listed.data?.chats ?? []} />
            {chat && (
              <Link to="/$slug/agent" params={{ slug }} search={{}} className={ACTION}>
                <SquarePen size={14} />
                New chat
              </Link>
            )}
            <Link to="/$slug/settings/agents" params={{ slug }} className={ACTION}>
              <Changes size={14} />
              <span className="max-sm:sr-only">Changes and rules</span>
            </Link>
          </>
        }
      />
      <div className="flex min-h-0 flex-1">
        <History chats={listed.data?.chats ?? []} open={chat} />
        <div className="flex min-w-0 flex-1 flex-col">
          {chat ? (
            <>
              <Conversation key={chat} chat={chat} />
              <div className="mx-auto w-full max-w-[760px] px-5 pb-3">
                {problem && (
                  <p role="alert" className="mb-2 text-center text-danger">
                    {errorMessage(problem)}
                  </p>
                )}
                {composer}
              </div>
            </>
          ) : (
            <div className="min-h-0 flex-1 overflow-y-auto">
              <div className="mx-auto flex w-full max-w-[700px] flex-col gap-6 px-5 pt-[16vh] pb-16">
                <h2 className="text-balance text-center font-semibold text-2xl text-fg">
                  What should the agent do?
                </h2>
                {unavailable ? (
                  <p className="text-center text-fg-tertiary">The agent is off: {unavailable}.</p>
                ) : (
                  <>
                    {composer}
                    <ul className="flex flex-wrap justify-center gap-2">
                      {STARTS.map((each) => (
                        <li key={each.label}>
                          <button
                            type="button"
                            onClick={() => {
                              setDraft(each.prompt);
                              box.current?.focus();
                            }}
                            className="h-8 rounded-full bg-control px-3.5 font-medium text-fg-secondary text-xs hover:bg-control-hover hover:text-fg"
                          >
                            {each.label}
                          </button>
                        </li>
                      ))}
                    </ul>
                  </>
                )}
                {problem && (
                  <p role="alert" className="text-center text-danger">
                    {errorMessage(problem)}
                  </p>
                )}
              </div>
            </div>
          )}
        </div>
      </div>
    </>
  );
}
