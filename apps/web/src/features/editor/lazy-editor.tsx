/** The editor, fetched apart from the first screen: it is a large share of the code. */
import { lazy, Suspense } from "react";
import type { RichTextEditorProps } from "./rich-text-editor";

const load = () => import("./rich-text-editor");
const Editor = lazy(() => load().then((m) => ({ default: m.RichTextEditor })));

/** Fetches it ahead, once the page is idle, so that opening a text does not wait. */
export function preloadEditor() {
  const later = window.requestIdleCallback ?? ((run: () => void) => window.setTimeout(run, 2000));
  later(() => void load());
}

export function RichTextEditor(props: RichTextEditorProps) {
  return (
    <Suspense fallback={<div className={props.className} aria-busy="true" />}>
      <Editor {...props} />
    </Suspense>
  );
}
