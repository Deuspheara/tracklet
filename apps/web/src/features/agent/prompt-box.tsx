/** The one box an agent is asked from: what to do, and the button that sends it. */
import { ArrowUp } from "lucide-react";
import { type RefObject, useId } from "react";
import { Button } from "@/components/ui/button";

export function PromptBox({
  value,
  onChange,
  onSend,
  sending,
  hint,
  ref,
}: {
  value: string;
  onChange: (value: string) => void;
  onSend: () => void;
  sending: boolean;
  /** What bounds a run, said under the box. */
  hint: string;
  ref?: RefObject<HTMLTextAreaElement | null>;
}) {
  const described = useId();
  const ready = !sending && value.trim() !== "";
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
          aria-label="What the agent should do"
          aria-describedby={described}
          placeholder="Ask the agent to link a pull request to an issue"
          maxLength={8000}
          rows={2}
          value={value}
          onChange={(event) => onChange(event.target.value)}
          onKeyDown={(event) => {
            // Enter sends, Shift and Enter make a line; an input method keeps its Enter.
            if (event.key !== "Enter" || event.shiftKey || event.nativeEvent.isComposing) return;
            event.preventDefault();
            if (ready) onSend();
          }}
          className="field-sizing-content max-h-60 min-h-14 w-full resize-none bg-transparent px-3 pt-2 text-title text-fg outline-none placeholder:text-fg-tertiary"
        />
        <div className="flex justify-end">
          <Button
            type="submit"
            size="icon"
            aria-label="Start"
            disabled={!ready}
            className="rounded-full"
          >
            <ArrowUp />
          </Button>
        </div>
      </div>
      <p id={described} className="mt-2 text-center text-xs text-fg-tertiary">
        {hint}
      </p>
    </form>
  );
}
