/**
 * Chatting with the agent: the chats, the open one and the box to write in. The record of
 * changes and the admin's rules stay in settings.
 */

import { useQuery } from "@tanstack/react-query";
import { Link, useNavigate } from "@tanstack/react-router";
import { History as Changes, SquarePen } from "lucide-react";
import { useRef, useState } from "react";
import { errorMessage, refusal } from "@/api/errors";
import { bounds } from "@/features/settings/agents/limits";
import { useCreditsRefresh } from "@/features/settings/billing/credits-left";
import { NoCreditsLeft } from "@/features/settings/billing/offer";
import { PageHeader } from "@/features/shell/page-header";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { agentQueries, isGoing, useSend, useStop } from "./api";
import { Conversation } from "./conversation";
import { History, HistoryMenu } from "./history";
import { PromptBox } from "./prompt-box";

const STARTS = [
  { label: t("agent.start.next"), prompt: t("agent.start.nextPrompt") },
  { label: t("agent.start.summarise"), prompt: t("agent.start.summarisePrompt") },
  { label: t("agent.start.file"), prompt: t("agent.start.filePrompt") },
  { label: t("agent.start.link"), prompt: t("agent.start.linkPrompt") },
];

const ACTION =
  "ui-button flex h-7 items-center gap-1.5 rounded-full px-3 font-medium text-fg-tertiary text-xs hover:bg-row-hover hover:text-fg";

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
  // A turn that stopped, or that waits for an approval, has spent what it will for now.
  const idle = last && !["queued", "running"].includes(last.status);
  useCreditsRefresh(idle ? `${last.id}:${last.status}` : undefined);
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
      placeholder={chat ? t("agent.reply") : t("agent.ask")}
      hint={t("agent.rights", { limits: rules })}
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
        crumbs={title ? [t("nav.agent"), title] : [t("nav.agent")]}
        actions={
          <>
            <HistoryMenu chats={listed.data?.chats ?? []} />
            {chat && (
              <Link to="/$slug/agent" params={{ slug }} search={{}} className={ACTION}>
                <SquarePen size={14} />
                {t("agent.newChat")}
              </Link>
            )}
            <Link to="/$slug/settings/agents" params={{ slug }} className={ACTION}>
              <Changes size={14} />
              <span className="max-sm:sr-only">{t("agent.changesAndRules")}</span>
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
                <NoCreditsLeft />
              </div>
            </>
          ) : (
            <div className="min-h-0 flex-1 overflow-y-auto">
              <div className="mx-auto flex w-full max-w-[700px] flex-col gap-6 px-5 pt-[16vh] pb-16">
                <h2 className="text-balance text-center font-semibold text-2xl text-fg">
                  {t("agent.heading")}
                </h2>
                {unavailable ? (
                  <p className="text-center text-fg-tertiary">
                    {t("agent.off", { why: refusal(unavailable).replace(/\.$/, "") })}
                  </p>
                ) : (
                  <>
                    {composer}
                    <NoCreditsLeft />
                    <ul className="flex flex-wrap justify-center gap-2">
                      {STARTS.map((each) => (
                        <li key={each.label}>
                          <button
                            type="button"
                            onClick={() => {
                              setDraft(each.prompt);
                              box.current?.focus();
                            }}
                            className="ui-button h-8 rounded-full bg-control px-3.5 font-medium text-fg-secondary text-xs hover:bg-control-hover hover:text-fg"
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
