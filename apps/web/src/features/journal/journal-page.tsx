import { useNavigate } from "@tanstack/react-router";
import { PageHeader } from "@/features/shell/page-header";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import type { Who } from "./api";
import { Journal } from "./journal";

export function JournalPage({ who, mine }: { who: Who; mine: boolean }) {
  const { slug } = useWorkspace();
  const navigate = useNavigate();
  const show = (next: { who: Who; mine: boolean }) =>
    void navigate({
      to: "/$slug/journal",
      params: { slug },
      search: { who: next.who === "all" ? undefined : next.who, mine: next.mine || undefined },
      replace: true,
    });
  return (
    <>
      <PageHeader crumbs={[t("journal.title")]} />
      <Journal
        who={who}
        onWho={(next) => show({ who: next, mine })}
        mine={mine}
        onMine={(next) => show({ who, mine: next })}
      />
    </>
  );
}
