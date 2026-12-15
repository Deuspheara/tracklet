/** The editor, fetched apart from the first screen: it is a large share of the code. */
import { lazy, Suspense, useMemo, useState } from "react";
import { LoadBoundary } from "@/components/tracklet/load-boundary";
import type { RichTextEditorProps } from "./rich-text-editor";

const load = () => import("./rich-text-editor");
const fetchEditor = () => lazy(() => load().then((m) => ({ default: m.RichTextEditor })));

/** Fetches it ahead, once the page is idle, so that opening a text does not wait. */
export function preloadEditor() {
  const later = window.requestIdleCallback ?? ((run: () => void) => window.setTimeout(run, 2000));
  later(() => void load());
}

export function RichTextEditor(props: RichTextEditorProps) {
  // A failed fetch stays failed inside its lazy component: a retry makes a new one.
  const [attempt, setAttempt] = useState(0);
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new attempt is the point
  const Editor = useMemo(fetchEditor, [attempt]);
  return (
    <LoadBoundary className={props.className} onRetry={() => setAttempt((n) => n + 1)}>
      <Suspense fallback={<div className={props.className} aria-busy="true" />}>
        <Editor {...props} />
      </Suspense>
    </LoadBoundary>
  );
}
