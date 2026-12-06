/**
 * Which kind of device the app runs on. The width alone cannot tell a 1366px laptop from an 11"
 * tablet, so the primary pointer decides: a finger makes a tablet, a mouse or trackpad a desktop,
 * Chromebooks with a touchscreen included.
 */

export type Form = "phone" | "tablet" | "desktop";

/** A phone-sized window, whatever the pointer: the same rule as `useNarrow`. */
export const PHONE_QUERY = "(max-width: 767px)";
/** A finger as the primary pointer, with nothing that hovers. */
export const TOUCH_QUERY = "(pointer: coarse) and (hover: none)";
/** On a tablet, the list and the open issue side by side. */
export const SPLIT_QUERY = "(min-width: 840px)";
/** On a tablet, the full sidebar in place of the rail. */
export const LARGE_QUERY = "(min-width: 1200px)";

export function formOf({ phone, touch }: { phone: boolean; touch: boolean }): Form {
  if (phone) return "phone";
  return touch ? "tablet" : "desktop";
}
