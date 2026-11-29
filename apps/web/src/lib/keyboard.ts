/** Whether a key press belongs to something being written in. */
export function isTyping(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  return (
    target.isContentEditable ||
    target.closest(
      "input, textarea, select, [contenteditable=true], [role=menu], [role=listbox]",
    ) !== null
  );
}

/** Whether a dialog or popover is up. One that is animating away no longer counts. */
export const isDialogOpen = () =>
  document.querySelector("[role=dialog]:not([data-closed])") !== null;

/** The keys that start a sequence, such as G then P. */
const PREFIXES = new Set(["g", "o", "m", "w"]);
/** How long a sequence waits for its next key: tinykeys's. */
const SEQUENCE_MS = 1000;

const seconds = new WeakSet<Event>();
/** When the sequence under way began; none is, long ago. */
let started = Number.NEGATIVE_INFINITY;

if (typeof window !== "undefined") {
  // Heard before any binding, whichever order they were made in.
  window.addEventListener(
    "keydown",
    (event) => {
      if (event.key === "Shift") return;
      const follows = performance.now() - started < SEQUENCE_MS;
      if (follows) seconds.add(event);
      const starts =
        !follows &&
        !isTyping(event.target) &&
        !event.metaKey &&
        !event.ctrlKey &&
        PREFIXES.has(event.key);
      started = starts ? performance.now() : Number.NEGATIVE_INFINITY;
    },
    true,
  );
}

/** Whether this press ends a sequence, so that it is not also the key it would be alone. */
export const isSecondKey = (event: Event) => seconds.has(event);
