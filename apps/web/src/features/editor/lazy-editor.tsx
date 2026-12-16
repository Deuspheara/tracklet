/** The editor, fetched apart from the first screen: it is a large share of the code. */
import { Suspense, useState } from "react";
import { LoadBoundary } from "@/components/tracklet/load-boundary";
import { preloadable } from "@/lib/preloadable";
import type { RichTextEditorProps } from "./rich-text-editor";

const editor = preloadable<RichTextEditorProps>(() =>
  import("./rich-text-editor").then((m) => m.RichTextEditor),
);

/** Fetches it ahead, once the page is idle, so that opening a text does not wait. */
export const preloadEditor = editor.preload;

export function RichTextEditor(props: RichTextEditorProps) {
  // A failed fetch stays failed inside its lazy component: a retry makes a new one.
  const [attempt, setAttempt] = useState(0);
  const Editor = editor.useComponent(attempt);
  return (
    <LoadBoundary className={props.className} onRetry={() => setAttempt((n) => n + 1)}>
      <Suspense fallback={<div className={props.className} aria-busy="true" />}>
        <Editor {...props} />
      </Suspense>
    </LoadBoundary>
  );
}
