import { useSyncExternalStore } from "react";
import { type Form, formOf, PHONE_QUERY, TOUCH_QUERY } from "./form";

const matches = (query: string) => window.matchMedia?.(query).matches ?? false;

function watch(queries: string[], changed: () => void) {
  const lists = queries.flatMap((q) => window.matchMedia?.(q) ?? []);
  for (const list of lists) list.addEventListener("change", changed);
  return () => {
    for (const list of lists) list.removeEventListener("change", changed);
  };
}

/** Whether a media query matches, kept up to date. */
export function useMedia(query: string): boolean {
  return useSyncExternalStore(
    (changed) => watch([query], changed),
    () => matches(query),
  );
}

const currentForm = (): Form =>
  formOf({ phone: matches(PHONE_QUERY), touch: matches(TOUCH_QUERY) });

/** The kind of device: phone, tablet or desktop. */
export function useForm(): Form {
  return useSyncExternalStore((changed) => watch([PHONE_QUERY, TOUCH_QUERY], changed), currentForm);
}

/**
 * Keeps `data-form` on `<html>` so that styles for one kind of device are gated by it: every
 * tablet rule starts with `[data-form="tablet"]`.
 */
export function startForm(root: HTMLElement = document.documentElement) {
  const set = () => {
    root.dataset.form = currentForm();
  };
  set();
  return watch([PHONE_QUERY, TOUCH_QUERY], set);
}
