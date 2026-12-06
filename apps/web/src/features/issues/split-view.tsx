/**
 * A list page on a tablet: from 840px the list keeps a column and the picked issue opens beside
 * it; below, the issue takes the page until you go back. The open issue is in the address
 * (`?issue=ENG-12`), so back, reload and sharing keep it. Phones and desktops get the page as it
 * was.
 */
import { useNavigate, useSearch } from "@tanstack/react-router";
import { type ReactNode, useMemo } from "react";
import { EmptyState } from "@/components/tracklet/empty-state";
import { IssuePage } from "@/features/issue-detail/issue-page";
import { SPLIT_QUERY } from "@/features/shell/form";
import { useForm, useMedia } from "@/features/shell/use-form";
import { type IssueOpener, IssueOpenerContext } from "./issue-opener";

export function SplitView({ children }: { children: ReactNode }) {
  return useForm() === "tablet" ? <TabletSplit>{children}</TabletSplit> : children;
}

function TabletSplit({ children }: { children: ReactNode }) {
  const split = useMedia(SPLIT_QUERY);
  const navigate = useNavigate();
  const { issue } = useSearch({ strict: false }) as { issue?: string };
  const opener = useMemo<IssueOpener>(
    () => ({
      current: issue,
      open: (identifier) =>
        void navigate({
          to: ".",
          search: (current: Record<string, unknown>) => ({ ...current, issue: identifier }),
        }),
    }),
    [issue, navigate],
  );
  const back = () =>
    void navigate({
      to: ".",
      search: (current: Record<string, unknown>) => ({ ...current, issue: undefined }),
    });

  if (!split) {
    return (
      <IssueOpenerContext value={opener}>
        {issue ? <IssuePage key={issue} identifier={issue} pane={{ onBack: back }} /> : children}
      </IssueOpenerContext>
    );
  }
  return (
    <IssueOpenerContext value={opener}>
      <div className="@container flex min-h-0 flex-1">
        <div
          data-split="list"
          className="flex w-[340px] shrink-0 flex-col overflow-hidden border-r border-subtle @min-[1000px]:w-[400px]"
        >
          {children}
        </div>
        <section aria-label="Open issue" className="flex min-w-0 flex-1 flex-col">
          {issue ? (
            <IssuePage key={issue} identifier={issue} pane={{}} />
          ) : (
            <EmptyState title="No issue open">
              Pick an issue in the list to read it here.
            </EmptyState>
          )}
        </section>
      </div>
    </IssueOpenerContext>
  );
}
