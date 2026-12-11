/** The agent's reasoning and the steps it took: quiet lines that open on what is behind them. */

import { cn } from "cn";
import {
  ChevronRight,
  CircleAlert,
  Eye,
  GitPullRequest,
  LoaderCircle,
  MessageSquare,
  PencilLine,
  Plus,
  Search,
  Sparkles,
  Trash2,
} from "lucide-react";
import { type ReactNode, useState } from "react";
import { errorMessage } from "@/api/errors";
import { Button } from "@/components/ui/button";
import { ApprovalCard } from "@/features/settings/agents/approval-card";
import { sentence } from "@/features/settings/agents/words";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { type ToolBlock, useUndo } from "./api";
import { ResultCard } from "./cards";
import { Markdown } from "./markdown";
import { cardOf } from "./results";
import { callingWords, stepWords } from "./tool-words";

const LINE =
  "flex min-h-7 w-fit max-w-full items-center gap-2 rounded-md text-left text-fg-tertiary";

function iconOf(name: string) {
  if (name.includes("pr_to") || name.includes("pull")) return GitPullRequest;
  if (name.startsWith("search")) return Search;
  if (name.startsWith("list") || name.startsWith("get") || name.startsWith("read")) return Eye;
  if (name.startsWith("create") || name.startsWith("add")) return Plus;
  if (name === "comment" || name.startsWith("post")) return MessageSquare;
  if (name.startsWith("delete") || name.startsWith("archive")) return Trash2;
  return PencilLine;
}

function Disclosure({
  icon,
  label,
  open,
  onToggle,
  children,
}: {
  icon: ReactNode;
  label: string;
  open: boolean;
  onToggle: () => void;
  children: ReactNode;
}) {
  return (
    <div className="flex flex-col gap-1.5">
      <button
        type="button"
        aria-expanded={open}
        onClick={onToggle}
        className={`${LINE} hover:text-fg`}
      >
        {icon}
        <span className="truncate">{label}</span>
        <ChevronRight
          size={13}
          aria-hidden
          className={cn("shrink-0 transition-transform", open && "rotate-90")}
        />
      </button>
      {open && <div className="ml-[7px] border-l border-strong pl-4">{children}</div>}
    </div>
  );
}

/** `live`: still being written, so open unless closed. */
export function Thinking({ text, live = false }: { text: string; live?: boolean }) {
  const [chosen, setChosen] = useState<boolean | null>(null);
  const open = chosen ?? live;
  return (
    <Disclosure
      icon={<Sparkles size={14} aria-hidden className={live ? "animate-pulse" : ""} />}
      label={live ? t("agent.thinking") : t("agent.thought")}
      open={open}
      onToggle={() => setChosen(!open)}
    >
      <div className="max-h-72 overflow-y-auto py-0.5 text-fg-tertiary [&_.md]:text-fg-tertiary">
        <Markdown text={text} />
      </div>
    </Disclosure>
  );
}

export function Calling({ name }: { name: string }) {
  return (
    <p className={LINE}>
      <LoaderCircle size={14} aria-hidden className="animate-spin" />
      {callingWords(name)}…
    </p>
  );
}

export function Step({ step, batch, going }: { step: ToolBlock; batch: number; going: boolean }) {
  const { id: ws } = useWorkspace();
  const undo = useUndo(ws);
  const [open, setOpen] = useState(false);
  const card = step.status === "done" ? cardOf(step.result) : null;
  const Icon = iconOf(step.name);
  const wrong = ["refused", "failed"].includes(step.status);
  const busy = going && ["proposed", "allowed"].includes(step.status);
  const details = [step.summary, step.problem && sentence(step.problem)].filter(Boolean);
  return (
    <div className="flex flex-col gap-2">
      <Disclosure
        icon={
          busy ? (
            <LoaderCircle size={14} aria-hidden className="animate-spin" />
          ) : wrong ? (
            <CircleAlert size={14} aria-hidden className="text-danger" />
          ) : (
            <Icon size={14} aria-hidden />
          )
        }
        label={stepWords(step)}
        open={open}
        onToggle={() => setOpen(!open)}
      >
        <p className="whitespace-pre-wrap break-words py-0.5 text-xs text-fg-tertiary">
          {details.join("\n") || t("agent.nothingMore")}
        </p>
      </Disclosure>
      {step.approval && (
        <ul className="overflow-hidden rounded-2xl border border-strong bg-raised">
          <ApprovalCard approval={step.approval} batch={batch} />
        </ul>
      )}
      {card && <ResultCard card={card} />}
      {step.can_undo && step.call && (
        <div className="flex items-center gap-3">
          <Button
            size="sm"
            variant="outline"
            disabled={undo.isPending}
            onClick={() => step.call && undo.mutate(step.call)}
          >
            {t("common.undo")}
          </Button>
          {undo.error && (
            <p role="alert" className="text-xs text-danger">
              {errorMessage(undo.error)}
            </p>
          )}
        </div>
      )}
    </div>
  );
}
