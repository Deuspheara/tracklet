/** The open chat, following what is written unless the person has scrolled up to read. */

import { useQuery } from "@tanstack/react-query";
import { ArrowDown } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { errorMessage } from "@/api/errors";
import { Button } from "@/components/ui/button";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { agentQueries } from "./api";
import { TurnView } from "./turn";

/** How near the end still counts as reading the end. */
const NEAR = 80;

export function Conversation({ chat }: { chat: string }) {
  const { id: ws } = useWorkspace();
  const query = useQuery(agentQueries.chat(ws, chat));
  const scroller = useRef<HTMLDivElement>(null);
  const [following, setFollowing] = useState(true);

  // A new message of one's own is gone to.
  const sent = query.data?.turns.length;
  useEffect(() => {
    if (sent) setFollowing(true);
  }, [sent]);
  useEffect(() => {
    const at = scroller.current;
    if (following && at && query.data) at.scrollTop = at.scrollHeight;
  }, [following, query.data]);

  return (
    <div className="relative flex min-h-0 flex-1 flex-col">
      <div
        ref={scroller}
        onScroll={(event) => {
          const at = event.currentTarget;
          setFollowing(at.scrollHeight - at.scrollTop - at.clientHeight < NEAR);
        }}
        className="min-h-0 flex-1 overflow-y-auto"
      >
        <div className="mx-auto flex w-full max-w-[760px] flex-col gap-8 px-5 pt-6 pb-8">
          {query.error && (
            <p role="alert" className="text-center text-danger">
              {errorMessage(query.error)}
            </p>
          )}
          {query.data?.turns.map((turn) => (
            <TurnView key={turn.id} turn={turn} batch={query.data.batch} />
          ))}
        </div>
      </div>
      {!following && (
        <Button
          variant="outline"
          size="icon"
          aria-label={t("agent.latest")}
          className="absolute bottom-2 left-1/2 -translate-x-1/2 rounded-full bg-popover"
          onClick={() => setFollowing(true)}
        >
          <ArrowDown />
        </Button>
      )}
    </div>
  );
}
