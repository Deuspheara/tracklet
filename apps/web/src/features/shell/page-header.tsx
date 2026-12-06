/** The 40px bar on top of every page: sidebar toggle, history, breadcrumbs, page actions. */
import { useRouter } from "@tanstack/react-router";
import { ChevronLeft, ChevronRight, PanelLeft } from "lucide-react";
import { Fragment, type ReactNode } from "react";
import { IconButton } from "@/components/tracklet/icon-button";
import { useShell } from "./shell-state";

export function PageHeader({
  crumbs,
  actions,
  lead,
}: {
  crumbs: ReactNode[];
  actions?: ReactNode;
  /** In place of the sidebar and history buttons, for a page shown in a pane. */
  lead?: ReactNode;
}) {
  const { toggleSidebar } = useShell();
  const { history } = useRouter();
  return (
    <header className="flex h-(--size-header-h) shrink-0 items-center gap-1 border-b border-subtle px-3">
      {lead !== undefined ? (
        lead
      ) : (
        <>
          <IconButton label="Toggle sidebar" onClick={toggleSidebar}>
            <PanelLeft size={16} />
          </IconButton>
          <span className="hidden items-center sm:flex">
            <IconButton label="Back" onClick={() => history.back()}>
              <ChevronLeft size={16} />
            </IconButton>
            <IconButton label="Forward" onClick={() => history.forward()}>
              <ChevronRight size={16} />
            </IconButton>
          </span>
        </>
      )}
      <nav aria-label="Breadcrumb" className="ml-2 flex min-w-0 items-center gap-2">
        {crumbs.map((crumb, i) => (
          // biome-ignore lint/suspicious/noArrayIndexKey: crumbs have no identity of their own
          <Fragment key={i}>
            {i > 0 && (
              <ChevronRight size={12} className="shrink-0 text-fg-quaternary" aria-hidden />
            )}
            {i === crumbs.length - 1 ? (
              <h1 className="truncate font-medium text-fg">{crumb}</h1>
            ) : (
              <span className="truncate text-fg-tertiary">{crumb}</span>
            )}
          </Fragment>
        ))}
      </nav>
      {actions && <div className="ml-auto flex shrink-0 items-center gap-1.5">{actions}</div>}
    </header>
  );
}
