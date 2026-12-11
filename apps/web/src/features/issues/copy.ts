/** What of an issue can be put on the clipboard, as the desktop offers it. */

import type { IssueSummary } from "@/api/generated";
import { copyText } from "@/components/tracklet/form";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { fullPath } from "@/lib/paths";
import { branchName } from "./branch";

/** In the order the menus list them. */
export const COPY_FIELDS = [
  { field: "link", label: t("issue.copyLink") },
  { field: "id", label: t("issue.copyId") },
  { field: "branch", label: t("issue.copyBranch") },
  { field: "title", label: t("issue.copyTitle") },
] as const;

export type CopyField = (typeof COPY_FIELDS)[number]["field"];

type Copyable = Pick<IssueSummary, "identifier" | "title">;

export function useCopyIssue() {
  const { slug, directory, lookups } = useWorkspace();
  return (issue: Copyable, field: CopyField) => {
    const me = lookups.users.get(directory.me.user_id)?.name.split(" ")[0] ?? "me";
    const texts: Record<CopyField, [text: string, said: string]> = {
      link: [
        `${window.location.origin}${fullPath(`/${slug}/issue/${issue.identifier}`)}`,
        t("copy.link"),
      ],
      id: [issue.identifier, t("copy.id")],
      branch: [branchName(me, issue.identifier, issue.title), t("copy.branch")],
      title: [issue.title, t("copy.title")],
    };
    copyText(...texts[field]);
  };
}
