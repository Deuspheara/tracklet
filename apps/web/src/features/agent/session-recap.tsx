/** A session's recap in three lines, each opening on its list. */

import { ChevronRight } from "lucide-react";
import { callTitle, statusWord } from "@/features/settings/agents/words";
import { t } from "@/i18n";
import type { Recap } from "./recap";

interface Item {
  key: string;
  text: string;
}

function Line({ label, items }: { label: string; items: Item[] }) {
  if (items.length === 0) return <p className="pl-4.5">{label}</p>;
  return (
    <details className="group">
      <summary className="flex cursor-pointer list-none items-center gap-1 hover:text-fg [&::-webkit-details-marker]:hidden">
        <ChevronRight
          size={14}
          aria-hidden
          className="shrink-0 transition-transform group-open:rotate-90"
        />
        {label}
      </summary>
      <ul className="flex flex-col gap-0.5 py-1 pl-4.5 text-fg-tertiary">
        {items.map((item) => (
          <li key={item.key} className="break-words">
            {item.text}
          </li>
        ))}
      </ul>
    </details>
  );
}

/** Nothing at all for a session that changed nothing and reported nothing. */
export function SessionRecap({ recap }: { recap: Recap | null | undefined }) {
  if (!recap) return null;
  const { done, not_done, reported } = recap;
  if (done.length === 0 && not_done.length === 0 && !reported) return null;
  const said = [
    ...(reported?.not_done ?? []).map((text) => t("agent.recap.leftItem", { text })),
    ...(reported?.unsure ?? []).map((text) => t("agent.recap.unsureItem", { text })),
  ];
  return (
    <section
      aria-label={t("agent.recap.title")}
      className="flex w-full flex-col gap-0.5 rounded-xl border border-strong px-3 py-2 text-xs text-fg-secondary"
    >
      <p className="font-medium text-fg">{t("agent.recap.title")}</p>
      <Line
        label={
          done.length ? t("agent.recap.done", { number: done.length }) : t("agent.recap.doneNone")
        }
        items={done.map((call) => ({ key: call.call_id, text: callTitle(call) }))}
      />
      <Line
        label={
          not_done.length
            ? t("agent.recap.notDone", { number: not_done.length })
            : t("agent.recap.notDoneNone")
        }
        items={not_done.map((call) => ({
          key: call.call_id,
          text: `${callTitle(call)} · ${statusWord(call.status)}`,
        }))}
      />
      <Line
        label={
          said.length ? t("agent.recap.said", { number: said.length }) : t("agent.recap.saidNone")
        }
        items={said.map((text, at) => ({ key: `${at}:${text}`, text }))}
      />
    </section>
  );
}
