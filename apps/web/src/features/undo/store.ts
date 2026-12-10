/** What was done to issues here, newest last, so that it can be taken back and done again. */
import type { IssuePatch } from "@/api/generated";

export type Step =
  | {
      kind: "patch";
      /** What it changed, for the note that says it was taken back. */
      what: string;
      changes: { id: string; before: IssuePatch; after: IssuePatch }[];
    }
  | { kind: "archive" | "trash"; what: string; ids: string[] };

/** Older steps are forgotten. */
const MOST = 50;

interface History {
  done: Step[];
  undone: Step[];
}

const histories = new Map<string, History>();

function historyOf(ws: string): History {
  let history = histories.get(ws);
  if (!history) {
    history = { done: [], undone: [] };
    histories.set(ws, history);
  }
  return history;
}

/** Forget the history of every workspace: nobody is signed in any more. */
export function forgetUndo() {
  histories.clear();
}

/** Something new was done: what had been taken back can no longer be done again. */
export function record(ws: string, step: Step): Step {
  const history = historyOf(ws);
  history.done = [...history.done, step].slice(-MOST);
  history.undone = [];
  return step;
}

/** The latest step, or `wanted` if it still stands, now counted as taken back. */
export function takeBack(ws: string, wanted?: Step): Step | undefined {
  const history = historyOf(ws);
  const step = wanted ?? history.done.at(-1);
  if (!step || !history.done.includes(step)) return undefined;
  history.done = history.done.filter((s) => s !== step);
  history.undone.push(step);
  return step;
}

/** The step last taken back, now counted as done. */
export function takeAgain(ws: string): Step | undefined {
  const history = historyOf(ws);
  const step = history.undone.pop();
  if (step) history.done.push(step);
  return step;
}
