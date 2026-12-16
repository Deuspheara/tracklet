/** The 40px bar on top of every page: sidebar toggle, history, breadcrumbs, page actions. */

import { useRouter } from "@tanstack/react-router";
import { ChevronLeft, ChevronRight, PanelLeft } from "lucide-react";
import { createContext, Fragment, type ReactNode, use } from "react";
import { IconButton } from "@/components/tracklet/icon-button";
import { t } from "@/i18n";
import { useTitle } from "@/lib/use-title";
import { useShell } from "./shell-state";

/** True where a header belongs to something shown inside another page, which names the tab. */
export const EmbeddedHeader = createContext(false);

export function PageHeader({
  title,
  crumbs,
  actions,
  after,
  lead,
}: {
  /** The tab's name, where the last crumb does not say it. */
  title?: string;
  crumbs: ReactNode[];
  actions?: ReactNode;
  /** Buttons that stand right after the last crumb. */
  after?: ReactNode;
  /** In place of the sidebar and history buttons, for a page shown in a pane. */
  lead?: ReactNode;
}) {
  const { toggleSidebar } = useShell();
  const { history } = useRouter();
  const last = crumbs.at(-1);
  // A header with its own lead is a pane beside a list: the list names the tab.
  const named = !use(EmbeddedHeader) && lead === undefined;
  useTitle(named ? (title ?? (typeof last === "string" ? last : undefined)) : undefined);
  return (
    <header className="flex h-(--size-header-h) shrink-0 items-center gap-1 border-b border-subtle px-3">
      {lead !== undefined ? (
        lead
      ) : (
        <>
          <IconButton label={t("header.toggleSidebar")} onClick={toggleSidebar}>
            <PanelLeft size={16} />
          </IconButton>
          <span className="hidden items-center sm:flex">
            <IconButton label={t("header.back")} onClick={() => history.back()}>
              <ChevronLeft size={16} />
            </IconButton>
            <IconButton label={t("header.forward")} onClick={() => history.forward()}>
              <ChevronRight size={16} />
            </IconButton>
          </span>
        </>
      )}
      <nav aria-label={t("header.breadcrumb")} className="ml-2 flex min-w-0 items-center gap-2">
        {crumbs.map((crumb, i) => (
          // biome-ignore lint/suspicious/noArrayIndexKey: crumbs have no identity of their own
          <Fragment key={i}>
            {i > 0 && (
              <ChevronRight
                size={12}
                className="shrink-0 text-fg-quaternary max-sm:hidden"
                aria-hidden
              />
            )}
            {i === crumbs.length - 1 ? (
              <h1 className="truncate font-medium text-fg">{crumb}</h1>
            ) : (
              // A narrow screen has room for where you are, not for the way there.
              <span className="truncate text-fg-tertiary max-sm:hidden">{crumb}</span>
            )}
          </Fragment>
        ))}
      </nav>
      {after && <div className="ml-1.5 flex shrink-0 items-center gap-1">{after}</div>}
      {actions && <div className="ml-auto flex shrink-0 items-center gap-1.5">{actions}</div>}
    </header>
  );
}
