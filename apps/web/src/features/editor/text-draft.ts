/**
 * The rules of saving a text as it is written, apart from React: what to send, what to do with a
 * newer text from the server, and what a refused save means.
 *
 * A save names the version it was made from. If the text changed meanwhile the server refuses,
 * and the person chooses; nothing is overwritten silently.
 */
import type { Description, Line } from "@/api/generated";
import { sameLines } from "./document";

export interface Draft {
  /** The version the edits are based on. */
  base: string;
  /** That text as the editor reports it, to tell an edit from a mere reload. */
  clean: Line[] | null;
  /** The editor's text. */
  current: Line[] | null;
  /** Raised to make the editor take `shown`. */
  revision: number;
  shown: Line[];
  /** The text that refused our save. */
  conflict: Description | null;
}

export const openDraft = (description: Description): Draft => ({
  base: description.version,
  clean: null,
  current: null,
  revision: 0,
  shown: description.lines,
  conflict: null,
});

export const isDirty = (draft: Draft) =>
  draft.clean !== null && draft.current !== null && !sameLines(draft.clean, draft.current);

/** The editor loaded `shown`. */
export const loaded = (draft: Draft, lines: Line[]): Draft => ({
  ...draft,
  clean: lines,
  current: lines,
});

export const edited = (draft: Draft, lines: Line[]): Draft => ({ ...draft, current: lines });

/** Show `description` instead of what the editor holds. */
export const adopt = (draft: Draft, description: Description): Draft => ({
  base: description.version,
  clean: null,
  current: null,
  revision: draft.revision + 1,
  shown: description.lines,
  conflict: null,
});

/** The server's text changed. Unsaved edits are kept; saving them will report the conflict. */
export const received = (draft: Draft, description: Description): Draft =>
  description.version === draft.base || isDirty(draft) ? draft : adopt(draft, description);

/** `sent` was saved as `version`. Edits made since stay unsaved. */
export const saved = (draft: Draft, sent: Line[], version: string): Draft => ({
  ...draft,
  base: version,
  clean: sent,
  conflict: null,
});

export const refused = (draft: Draft, theirs: Description): Draft => ({
  ...draft,
  conflict: theirs,
});

/** Keep our text: the next save is made on top of theirs. */
export const keepMine = (draft: Draft): Draft =>
  draft.conflict ? { ...draft, base: draft.conflict.version, conflict: null } : draft;
