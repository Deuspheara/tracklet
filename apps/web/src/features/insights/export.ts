/** The address of the CSV file of the issues a query admits. Pure. */
import type { IssueFilters } from "@/features/issues/queries";

export function exportHref(ws: string, filters: IssueFilters): string {
  const query = new URLSearchParams();
  for (const [name, value] of Object.entries(filters)) {
    if (value !== undefined && value !== null) query.set(name, String(value));
  }
  return `/api/web/workspaces/${ws}/export?${query}`;
}
