/** The one box an agent is asked from: what to say, and the button that sends or stops it. */

import { ArrowUp, Square } from "lucide-react";
import { type RefObject, useId } from "react";
import { Button } from "@/components/ui/button";
import { CreditsLeft } from "@/features/settings/billing/credits-left";
import { t } from "@/i18n";

export function PromptBox({
  value,
  onChange,
  onSend,
  onStop,
  sending,
  placeholder,
  hint,
  ref,
}: {
  value: string;
  onChange: (value: string) => void;
  onSend: () => void;
  /** Present while the agent answers: nothing can be sent, and it can be stopped. */
  onStop?: () => void;
  sending: boolean;
  placeholder: string;
  /** What bounds an answer, said under the box. */
  hint: string;
  ref?: RefObject<HTMLTextAreaElement | null>;
}) {
  const described = useId();
  const ready = !sending && !onStop && value.trim() !== "";
  return (
    <form
      onSubmit={(event) => {
        event.preventDefault();
        if (ready) onSend();
      }}
    >
      <div className="rounded-3xl border border-strong bg-raised p-2 shadow-sm focus-within:border-brand">
        <textarea
          ref={ref}
          aria-label={t("agent.message")}
          aria-describedby={described}
          placeholder={placeholder}
          maxLength={8000}
          rows={1}
          value={value}
          onChange={(event) => onChange(event.target.value)}
          onKeyDown={(event) => {
            // Enter sends, Shift and Enter make a line; an input method keeps its Enter.
            if (event.key !== "Enter" || event.shiftKey || event.nativeEvent.isComposing) return;
            event.preventDefault();
            if (ready) onSend();
          }}
          className="field-sizing-content max-h-60 min-h-10 w-full resize-none bg-transparent px-3 pt-2 text-title text-fg outline-none placeholder:text-fg-tertiary"
        />
        <div className="flex items-center justify-end gap-3">
          <CreditsLeft />
          {onStop ? (
            <Button
              size="icon"
              aria-label={t("agent.stop")}
              className="rounded-full"
              onClick={onStop}
            >
              <Square className="fill-current" />
            </Button>
          ) : (
            <Button
              type="submit"
              size="icon"
              aria-label={t("agent.send")}
              disabled={!ready}
              className="rounded-full"
            >
              <ArrowUp />
            </Button>
          )}
        </div>
      </div>
      <p id={described} className="mt-2 text-center text-xs text-fg-tertiary">
        {hint}
      </p>
    </form>
  );
}
