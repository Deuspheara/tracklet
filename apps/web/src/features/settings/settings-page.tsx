/** A settings page: the header bar and the readable column under it. */

import type { ComponentProps } from "react";
import { Page } from "@/components/tracklet/page";
import { PageHeader } from "@/features/shell/page-header";
import { t } from "@/i18n";

export function SettingsPage({
  crumbs,
  ...page
}: ComponentProps<typeof Page> & {
  /** Breadcrumbs under "Settings" that lead to this page; the title is the last. */
  crumbs?: string[];
}) {
  return (
    <>
      <PageHeader crumbs={[t("settings.title"), ...(crumbs ?? []), page.title]} />
      <Page {...page} />
    </>
  );
}
