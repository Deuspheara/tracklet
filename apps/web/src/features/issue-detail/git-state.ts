/**
 * How the pull requests, branches, commits and other products' issues (Sentry's) of an issue
 * read, as the desktop words them. Pure.
 */

import type { CodeLink } from "@/api/generated";
import { t } from "@/i18n";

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
      ? { label: t("git.resolved"), color: "text-brand" }
      : { label: t("git.unresolved"), color: "text-danger" };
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
        ? t("git.draft")
        : state === MERGED
          ? t("git.merged")
          : state === CLOSED
            ? t("git.closed")
            : t("git.open");
    return { label, color };
  }
  if (kind === COMMIT)
    return { label: state === MERGED ? t("git.merged") : t("git.pushed"), color };
  return { label: t("git.branch"), color };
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

/** What `chip` an issue's branch (TRK-208) shows: the server's `IssueBranch.chip`. */
export type BranchChip =
  | "uncommitted"
  | "committed"
  | "pushed"
  | "pr_open"
  | "mr_open"
  | "pr_draft"
  | "mr_draft"
  | "merged"
  | "closed";

const CHIP_LABELS: Record<BranchChip, string> = {
  uncommitted: t("git.uncommitted"),
  committed: t("git.committed"),
  pushed: t("git.pushed"),
  pr_open: t("git.prOpen"),
  mr_open: t("git.mrOpen"),
  pr_draft: t("git.draftPr"),
  mr_draft: t("git.draftMr"),
  merged: t("git.merged"),
  closed: t("git.closed"),
};

/** A code link as the chip reads it; `forge` is `github` or the other product's name. */
export interface ChipLink {
  forge: string;
  kind: number;
  state: number;
  repo: string;
  reference: string;
  /** When the forge last changed it. */
  updated: number;
}

/**
 * The chip of a branch someone works on, read from its issue's code links, as
 * `model::workspace_chip` reads it (checked against `workspace_chip_cases.json`): the newest pull
 * or merge request of the branch decides; else a branch link of that name is "Pushed"; else what
 * its person said. `link` is the index of the link that decided, if one did.
 */
export function workspaceChip(
  workspace: { branch: string; repo: string; status: number },
  links: ChipLink[],
): { chip: BranchChip; label: string; link: number | null } {
  const repo = workspace.repo.toLowerCase();
  const ofBranch = (l: ChipLink, kind: number) =>
    l.kind === kind && l.reference === workspace.branch && (!repo || l.repo.toLowerCase() === repo);
  const done = (chip: BranchChip, link: number | null) => ({
    chip,
    label: CHIP_LABELS[chip],
    link,
  });
  let pull: { link: ChipLink; at: number } | null = null;
  for (const [at, link] of links.entries()) {
    // The newest wins; of two as new, the later one, as the server breaks ties by id.
    if (ofBranch(link, PULL_REQUEST) && (!pull || link.updated >= pull.link.updated)) {
      pull = { link, at };
    }
  }
  if (pull) {
    const { state, forge } = pull.link;
    const kind = forge === "gitlab" ? "mr" : "pr";
    if (state === MERGED) return done("merged", pull.at);
    if (state === CLOSED) return done("closed", pull.at);
    return done(state === DRAFT ? `${kind}_draft` : `${kind}_open`, pull.at);
  }
  const branch = links.findIndex((l) => ofBranch(l, BRANCH));
  if (branch >= 0) return done("pushed", branch);
  return done(
    workspace.status === 2 ? "pushed" : workspace.status === 1 ? "committed" : "uncommitted",
    null,
  );
}

/** What a branch's chip says, from the server's `chip`. */
export const chipLabel = (chip: string) => CHIP_LABELS[chip as BranchChip] ?? chip;

/** A text colour class for a branch's chip, as `gitState` colours its links. */
export function chipColor(chip: string): string {
  if (chip === "merged") return "text-brand";
  if (chip === "closed") return "text-danger";
  return chip === "pr_open" || chip === "mr_open" ? "text-ok" : "text-fg-tertiary";
}
