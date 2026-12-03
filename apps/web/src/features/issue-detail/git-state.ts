/**
 * How the pull requests, branches, commits and other products' issues (Sentry's) of an issue
 * read, as the desktop words them. Pure.
 */
import type { CodeLink } from "@/api/generated";

const PULL_REQUEST = 0;
const BRANCH = 1;
const COMMIT = 2;
/** An issue at another product: a Sentry issue (ADR 0032). Open is unresolved, closed resolved. */
const ISSUE = 3;
const DRAFT = 1;
const MERGED = 2;
const CLOSED = 3;

export interface GitState {
  label: string;
  /** A text colour class. */
  color: string;
}

export function gitState(kind: number, state: number): GitState {
  if (kind === ISSUE) {
    return state === CLOSED
      ? { label: "Resolved", color: "text-brand" }
      : { label: "Unresolved", color: "text-danger" };
  }
  const color =
    state === MERGED
      ? "text-brand"
      : state === CLOSED
        ? "text-danger"
        : kind === PULL_REQUEST && state !== DRAFT
          ? "text-ok"
          : "text-fg-tertiary";
  if (kind === PULL_REQUEST) {
    const label =
      state === DRAFT
        ? "Draft"
        : state === MERGED
          ? "Merged"
          : state === CLOSED
            ? "Closed"
            : "Open";
    return { label, color };
  }
  if (kind === COMMIT) return { label: state === MERGED ? "Merged" : "Pushed", color };
  return { label: "Branch", color };
}

export type GitIcon =
  | "pull-request"
  | "draft"
  | "merged"
  | "closed"
  | "commit"
  | "branch"
  | "issue";

/** The picture in front of a link. */
export function gitIcon(kind: number, state: number): GitIcon {
  if (kind === ISSUE) return "issue";
  if (kind === COMMIT) return "commit";
  if (kind !== PULL_REQUEST) return "branch";
  if (state === DRAFT) return "draft";
  if (state === MERGED) return "merged";
  return state === CLOSED ? "closed" : "pull-request";
}

/** `app#12` (GitLab's merge requests `app!12`), the repository of a branch, or a short commit id. */
export function gitShort({ kind, repo, number, reference, provider }: CodeLink): string {
  const name = repo.slice(repo.lastIndexOf("/") + 1);
  if (kind === PULL_REQUEST) return `${name}${provider === "gitlab" ? "!" : "#"}${number}`;
  if (kind === ISSUE) return reference || `${name}#${number}`;
  return kind === COMMIT ? reference.slice(0, 7) : name;
}

/**
 * Pull requests first, then branches that have no pull request yet, then commits; the newest of
 * each on top. `links` come oldest first.
 */
export function orderLinks(links: CodeLink[]): CodeLink[] {
  const key = (l: CodeLink) => `${l.provider}\n${l.repo}\n${l.reference}`;
  const pulled = new Set(links.filter((l) => l.kind === PULL_REQUEST).map(key));
  return links
    .filter((l) => l.kind !== BRANCH || !pulled.has(key(l)))
    .toReversed()
    .sort((a, b) => a.kind - b.kind);
}
