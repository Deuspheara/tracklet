/** What of an issue can be put on the clipboard, as the desktop offers it. */
import type { IssueSummary } from "@/api/generated";
import { copyText } from "@/components/tracklet/form";
import { useWorkspace } from "@/features/workspace/context";
import { fullPath } from "@/lib/paths";
import { branchName } from "./branch";

/** In the order the menus list them. */
export const COPY_FIELDS = [
  { field: "link", label: "Copy link" },
  { field: "id", label: "Copy ID" },
  { field: "branch", label: "Copy git branch name" },
  { field: "title", label: "Copy title" },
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
        "Link copied",
      ],
      id: [issue.identifier, "ID copied"],
      branch: [branchName(me, issue.identifier, issue.title), "Branch name copied"],
      title: [issue.title, "Title copied"],
    };
    copyText(...texts[field]);
  };
}
