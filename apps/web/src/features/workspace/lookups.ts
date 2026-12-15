/** The directory, indexed by id. Pure. */

import type {
  Directory,
  DirectoryCycle,
  DirectoryLabel,
  DirectoryTeam,
  Person,
  ProjectRef,
  WorkflowStatus,
} from "@/api/generated";
import { t } from "@/i18n";
import { avatarColor } from "@/lib/colors";

export interface Lookups {
  teams: Map<string, DirectoryTeam>;
  /** Team by upper-case key, as in `ENG`. */
  teamsByKey: Map<string, DirectoryTeam>;
  states: Map<string, WorkflowStatus>;
  users: Map<string, Person>;
  /** By name, for places that only know whom they show by name. The first of equal names. */
  usersByName: Map<string, Person>;
  labels: Map<string, DirectoryLabel>;
  projects: Map<string, ProjectRef>;
  cycles: Map<string, DirectoryCycle>;
}

/** What the server calls a person whose account was erased (crates/server/src/erase.rs). */
export const DELETED_NAME = "Deleted user";

/** The directory with an erased person's name in the reader's language. */
export const withReadableNames = (directory: Directory): Directory =>
  directory.users.some((u) => u.name === DELETED_NAME)
    ? {
        ...directory,
        users: directory.users.map((u) =>
          u.name === DELETED_NAME ? { ...u, name: t("chrome.deletedUser") } : u,
        ),
      }
    : directory;

const byId = <T extends { id: string }>(items: T[]) => new Map(items.map((i) => [i.id, i]));

export function buildLookups(directory: Directory): Lookups {
  return {
    teams: byId(directory.teams),
    teamsByKey: new Map(directory.teams.map((t) => [t.key.toUpperCase(), t])),
    states: byId(directory.teams.flatMap((t) => t.states)),
    users: byId(directory.users),
    usersByName: new Map([...directory.users].reverse().map((u) => [u.name, u])),
    labels: byId(directory.labels),
    projects: byId(directory.projects),
    cycles: byId(directory.cycles),
  };
}

export const userName = (lookups: Lookups, id: string | null | undefined) =>
  (id && lookups.users.get(id)?.name) || t("chrome.someone");

export const teamColor = (team: DirectoryTeam) => team.color ?? avatarColor(team.name);

/** The labels an issue of `teamId` may carry: its team's and the workspace's. */
export const labelsFor = (directory: Directory, teamId: string) =>
  directory.labels.filter((l) => !l.team_id || l.team_id === teamId);
