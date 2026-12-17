/** What a row's wrapping box has pushed out of sight, so that the row can say so. */

import { useEffect, useRef, useState } from "react";

/** The words of one hidden item: given by `data-names`, else what its pills read. */
function words(item: HTMLElement): string[] {
  if (item.dataset.names !== undefined) return item.dataset.names.split("\n").filter(Boolean);
  const spoken = item.querySelector("[aria-label]")?.getAttribute("aria-label");
  const text = spoken ?? item.textContent;
  return text ? [text] : [];
}

/**
 * Watches the `data-pill` children of the box. The browser reports when one leaves or comes back,
 * so nothing is measured while scrolling. `content` changes when the items or their words do.
 */
export function useHiddenPills(content: string) {
  const box = useRef<HTMLDivElement>(null);
  const [hidden, setHidden] = useState<string[]>([]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: `content` says when to look again
  useEffect(() => {
    const root = box.current;
    if (!root || typeof IntersectionObserver === "undefined") return;
    const items = [...root.querySelectorAll<HTMLElement>("[data-pill]")];
    const out = new Set<Element>();
    const tell = () => {
      const next = items.filter((item) => out.has(item)).flatMap(words);
      setHidden((was) => (was.join("\n") === next.join("\n") ? was : next));
    };
    const observer = new IntersectionObserver(
      (entries) => {
        for (const entry of entries) {
          if (entry.intersectionRatio < 0.99) out.add(entry.target);
          else out.delete(entry.target);
        }
        tell();
      },
      { root, threshold: [0, 0.99] },
    );
    for (const item of items) observer.observe(item);
    tell();
    return () => observer.disconnect();
  }, [content]);
  return { box, hidden };
}
