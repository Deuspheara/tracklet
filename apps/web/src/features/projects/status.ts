/** How a project's status and health read, and how they are stored. */

import type { Health, ProjectStatus } from "@/api/generated";
import { t } from "@/i18n";

export const PROJECT_STATUS: Record<
  ProjectStatus,
  { label: string; kind: number; stored: number }
> = {
  backlog: { label: t("status.backlog"), kind: 0, stored: 4 },
  planned: { label: t("status.planned"), kind: 1, stored: 0 },
  in_progress: { label: t("status.inProgress"), kind: 2, stored: 1 },
  completed: { label: t("status.completed"), kind: 3, stored: 2 },
  canceled: { label: t("status.canceled"), kind: 4, stored: 3 },
};

/** In the order a project goes through them. */
export const PROJECT_STATUSES = Object.keys(PROJECT_STATUS) as ProjectStatus[];

export const HEALTH: Record<Health, { label: string; color: string; stored: number }> = {
  on_track: { label: t("health.onTrack"), color: "var(--t-ok)", stored: 0 },
  at_risk: { label: t("health.atRisk"), color: "var(--t-warn)", stored: 1 },
  off_track: { label: t("health.offTrack"), color: "var(--t-danger)", stored: 2 },
};

export const HEALTHS = Object.keys(HEALTH) as Health[];

/** The health a stored number names; unknown ones read as on track, as the server reads them. */
export const healthOf = (stored: number): Health =>
  HEALTHS.find((h) => HEALTH[h].stored === stored) ?? "on_track";

export const percent = (done: number, total: number) =>
  total === 0 ? 0 : Math.round((done / total) * 100);
