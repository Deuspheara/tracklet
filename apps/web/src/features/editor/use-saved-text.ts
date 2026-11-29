/** Saves a text as it is written, following `text-draft`. */
import { useEffect, useRef, useState } from "react";
import { errorMessage } from "@/api/errors";
import type { Description, Line } from "@/api/generated";
import * as drafts from "./text-draft";

/** Typing pauses this long before the text is sent. */
const PAUSE_MS = 900;

export type SaveState = "saved" | "unsaved" | "saving" | "failed";

/** What became of a save: the text stands as `version`, or someone else's text refused it. */
export type SaveResult = { version: string } | { theirs: Description };

export type Save = (lines: Line[], base: string) => Promise<SaveResult>;

export function useSavedText(server: Description, send: Save) {
  const draft = useRef(drafts.openDraft(server));
  const [view, setView] = useState(draft.current);
  const [state, setState] = useState<SaveState>("saved");
  const [failure, setFailure] = useState("");
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const sending = useRef(false);

  const set = (next: drafts.Draft) => {
    draft.current = next;
    setView(next);
  };

  const save = async () => {
    clearTimeout(timer.current);
    const { base, current, conflict } = draft.current;
    if (sending.current || conflict || !current || !drafts.isDirty(draft.current)) return;
    sending.current = true;
    setState("saving");
    try {
      const done = await send(current, base);
      sending.current = false;
      if ("theirs" in done) {
        set(drafts.refused(draft.current, done.theirs));
        setState("unsaved");
        return;
      }
      set(drafts.saved(draft.current, current, done.version));
      if (drafts.isDirty(draft.current)) await save();
      else setState("saved");
    } catch (error) {
      sending.current = false;
      setFailure(errorMessage(error));
      setState("failed");
    }
  };
  const flush = useRef(save);
  useEffect(() => {
    flush.current = save;
  });
  // Leaving the page sends what is not sent yet.
  useEffect(() => () => void flush.current(), []);

  const { version, lines } = server;
  useEffect(() => {
    if (sending.current) return;
    const next = drafts.received(draft.current, { version, lines });
    if (next !== draft.current) {
      draft.current = next;
      setView(next);
    }
  }, [version, lines]);

  return {
    content: view.shown,
    revision: view.revision,
    conflict: view.conflict,
    state,
    failure,
    onLoad: (loadedLines: Line[]) => set(drafts.loaded(draft.current, loadedLines)),
    onChange: (changed: Line[]) => {
      draft.current = drafts.edited(draft.current, changed);
      setState(drafts.isDirty(draft.current) ? "unsaved" : "saved");
      clearTimeout(timer.current);
      timer.current = setTimeout(() => void flush.current(), PAUSE_MS);
    },
    save: () => void flush.current(),
    takeTheirs: () => {
      if (draft.current.conflict) set(drafts.adopt(draft.current, draft.current.conflict));
      setState("saved");
    },
    keepMine: () => {
      set(drafts.keepMine(draft.current));
      void Promise.resolve().then(() => flush.current());
    },
  };
}
