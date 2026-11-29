/** The last few things searched for, kept in this browser. */
import { z } from "zod";

const KEY = "tracklet.recent-searches";
const KEPT = 6;

export function recentSearches(): string[] {
  try {
    return z.array(z.string()).parse(JSON.parse(localStorage.getItem(KEY) ?? "[]"));
  } catch {
    return [];
  }
}

export function rememberSearch(words: string) {
  const next = [words, ...recentSearches().filter((w) => w !== words)].slice(0, KEPT);
  try {
    localStorage.setItem(KEY, JSON.stringify(next));
  } catch {
    // Without storage nothing is remembered.
  }
}
