/** One message of the person's and everything the agent did and said in answer. */

import { CircleAlert, Copy } from "lucide-react";
import { toast } from "sonner";
import { IconButton } from "@/components/tracklet/icon-button";
import { credits } from "@/features/settings/agents/limits";
import { runWord, sentence } from "@/features/settings/agents/words";
import { t } from "@/i18n";
import { type Block, isGoing, type Turn } from "./api";
import { Markdown } from "./markdown";
import { SessionRecap } from "./session-recap";
import { Calling, Step, Thinking } from "./steps";

function Said({ block, batch, going, live }: Props) {
  if (block.type === "thinking") return <Thinking text={block.text} live={live} />;
  if (block.type === "text") return <Markdown text={block.text} />;
  if (block.type === "calling") return <Calling name={block.name} />;
  return <Step step={block} batch={batch} going={going} />;
}

interface Props {
  block: Block;
  batch: number;
  going: boolean;
  live: boolean;
}

export function TurnView({ turn, batch }: { turn: Turn; batch: number }) {
  const going = isGoing(turn.status);
  const words = turn.blocks.flatMap((b) => (b.type === "text" ? [b.text] : [])).join("\n\n");
  const blocks = [
    ...turn.blocks.map((block) => ({ block, live: false })),
    ...turn.live.map((block, i) => ({ block, live: i === turn.live.length - 1 })),
  ];
  // Between a step and the next reply there is nothing to show but that work goes on.
  const quiet = going && turn.status !== "waiting" && turn.live.length === 0;
  return (
    <article className="flex flex-col gap-4">
      <p className="ml-auto max-w-[85%] whitespace-pre-wrap break-words rounded-3xl bg-control px-4 py-2.5 text-title text-fg">
        {turn.prompt}
      </p>
      <div className="flex flex-col gap-3" aria-busy={going}>
        {blocks.map(({ block, live }, i) => (
          // biome-ignore lint/suspicious/noArrayIndexKey: blocks are only ever added at the end
          <Said key={i} block={block} batch={batch} going={going} live={live} />
        ))}
        {quiet && (
          <p role="status" className="flex h-6 items-center gap-2 text-fg-tertiary">
            <span aria-hidden className="size-2 animate-pulse rounded-full bg-brand" />
            {t("agent.working")}
          </p>
        )}
        {turn.problem && !going && (
          <p role="alert" className="flex items-start gap-2 text-fg-secondary">
            <CircleAlert size={15} aria-hidden className="mt-0.5 shrink-0 text-danger" />
            {sentence(turn.problem)}
          </p>
        )}
        {/* While the turn runs the recap is only part of it. */}
        {!going && <SessionRecap recap={turn.recap} />}
        {turn.status === "cancelled" && <p className="text-fg-tertiary">{runWord(turn)}.</p>}
        {!going && words && (
          <div className="-ml-1.5 flex items-center gap-2 text-xs text-fg-tertiary">
            <IconButton
              label={t("agent.copyAnswer")}
              onClick={() =>
                void navigator.clipboard.writeText(words).then(() => toast(t("agent.answerCopied")))
              }
            >
              <Copy size={14} />
            </IconButton>
            {!!turn.cost_credits && <span>{credits(turn.cost_credits)}</span>}
          </div>
        )}
      </div>
    </article>
  );
}
