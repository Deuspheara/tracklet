/** The description of the new issue: what is typed, and texts put there from elsewhere. */
import { useEffect, useEffectEvent, useState } from "react";
import type { Line } from "@/api/generated";
import { useMarkdown } from "./use-markdown";

export function useComposerText(initialMarkdown = "") {
  const [lines, setLines] = useState<Line[]>([]);
  const [shown, setShown] = useState<{ lines: Line[]; revision: number }>({
    lines: [],
    revision: 0,
  });
  const { toLines } = useMarkdown();

  /** Replace the text. */
  const show = (next: Line[]) => {
    setLines(next);
    setShown((was) => ({ lines: next, revision: was.revision + 1 }));
  };
  const showMarkdown = (markdown: string) => {
    // A failure is reported by the mutation; the text stays as it is.
    toLines(markdown).then(show, () => {});
  };
  const start = useEffectEvent(() => {
    if (initialMarkdown) showMarkdown(initialMarkdown);
  });
  useEffect(() => start(), []);

  return {
    lines,
    setLines,
    shown: shown.lines,
    revision: shown.revision,
    show,
    showMarkdown,
  };
}
