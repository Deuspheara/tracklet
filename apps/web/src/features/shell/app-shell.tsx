/** The frame of every workspace screen: sidebar, the inset main panel and the global dialogs. */

import { useParams, useRouterState } from "@tanstack/react-router";
import { type CSSProperties, type ReactNode, useEffect, useMemo, useState } from "react";
import { CommandKeys } from "@/features/commands/command-keys";
import { preloadEditor } from "@/features/editor/lazy-editor";
import { HelpDialog } from "@/features/help/help-dialog";
import { IssueCommandHost } from "@/features/issue-commands/command-host";
import { CreateIssueDialog } from "@/features/issues/create/create-issue-dialog";
import { CommandPalette } from "@/features/palette/command-palette";
import { PlanInvitation } from "@/features/settings/billing/offer";
import { SettingsNav } from "@/features/settings/nav";
import { useWorkspace } from "@/features/workspace/context";
import { useLiveUpdates } from "@/features/workspace/live";
import { t } from "@/i18n";
import { LARGE_QUERY } from "./form";
import { ResizeHandle } from "./resize-handle";
import { type IssueDraft, type Shell, ShellContext } from "./shell-state";
import { Sidebar } from "./sidebar";
import { SidebarRail } from "./sidebar-rail";
import { useSidebarOpen, useSidebarWidth } from "./sidebar-width";
import { useForm, useMedia } from "./use-form";
import { useNarrow } from "./use-narrow";

/** The full sidebar's width on a tablet: fixed, as nothing drags its edge with a finger. */
const TABLET_SIDEBAR_W = 260;

export function AppShell({ children }: { children: ReactNode }) {
  const { id, lookups } = useWorkspace();
  const online = useLiveUpdates(id);
  useEffect(preloadEditor, []);
  const { key } = useParams({ strict: false });
  const teamOfPage = key ? lookups.teamsByKey.get(key.toUpperCase())?.id : undefined;
  const narrow = useNarrow();
  // Settings have their own sidebar, in place of the app's.
  const settings = useRouterState({
    select: (s) => s.matches.some((m) => m.routeId.startsWith("/$slug/settings")),
  });
  // A tablet shows the rail, and the full sidebar from 1200px; below that, the full sidebar
  // slides over the page when asked. Settings keep their own sidebar.
  const tablet = useForm() === "tablet" && !settings;
  const large = useMedia(LARGE_QUERY);
  // A narrow window opens on the page; the sidebar slides over it when asked.
  const [storedOpen, toggleWide] = useSidebarOpen();
  // Settings keep their own sidebar open, whatever the app's is.
  const wide = storedOpen || settings;
  const [overlay, setOverlay] = useState(false);
  const [draft, setDraft] = useState<IssueDraft | null>(null);
  const [palette, setPalette] = useState(false);
  const [help, setHelp] = useState(false);
  const overlaid = narrow || (tablet && !large);
  const sidebarOpen = overlaid ? overlay : wide;
  // A desktop keeps the rail beside its sidebar; a tablet swaps one for the other.
  const railed = tablet ? !(large && wide) : !narrow;
  // The settings have the offer on their own page. Elsewhere it sits in the corner of a docked
  // sidebar, and at the foot of the page on a phone or a tablet's rail.
  const docked = sidebarOpen && !overlaid;
  const sidebar = settings ? (
    <SettingsNav />
  ) : (
    <Sidebar
      online={online}
      railed={railed}
      foot={docked ? <PlanInvitation place="corner" /> : undefined}
    />
  );
  const [storedWidth, resizeSidebar] = useSidebarWidth();
  const sidebarWidth = tablet ? TABLET_SIDEBAR_W : storedWidth;

  const shell = useMemo<Shell>(
    () => ({
      createIssue: (next = {}) => setDraft({ teamId: teamOfPage, ...next }),
      openPalette: () => setPalette(true),
      openHelp: () => setHelp(true),
      toggleSidebar: () => {
        if (overlaid) setOverlay((open) => !open);
        else if (!settings) toggleWide();
      },
      sidebarOpen,
      railed,
    }),
    [overlaid, railed, settings, sidebarOpen, teamOfPage, toggleWide],
  );

  return (
    <ShellContext value={shell}>
      <div
        className="flex h-full overflow-hidden bg-window"
        style={{ "--size-sidebar-w": `${sidebarWidth}px` } as CSSProperties}
      >
        {railed && (
          <aside
            aria-label={tablet ? t("sidebar.label") : t("rail.label")}
            className="flex shrink-0"
          >
            <SidebarRail />
          </aside>
        )}
        {sidebarOpen && !overlaid && (
          // A landmark, so that the sidebar and its edge are found by it.
          <aside aria-label={t("sidebar.label")} className="flex shrink-0">
            {sidebar}
            {!tablet && <ResizeHandle width={sidebarWidth} onResize={resizeSidebar} />}
          </aside>
        )}
        {sidebarOpen && overlaid && (
          <div className="fixed inset-0 z-40 flex">
            {/* Choosing a page closes the overlay. */}
            {/* biome-ignore lint/a11y/useKeyWithClickEvents: the links inside take the keyboard */}
            {/* biome-ignore lint/a11y/noStaticElementInteractions: closes after a link is followed */}
            <div
              className="h-full border-r border-panel shadow-xl"
              onClick={(e) => (e.target as Element).closest("a") && setOverlay(false)}
            >
              {sidebar}
            </div>
            <button
              type="button"
              aria-label={t("sidebar.close")}
              className="flex-1 bg-overlay"
              onClick={() => setOverlay(false)}
            />
          </div>
        )}
        <main
          className={`flex min-w-0 flex-1 flex-col overflow-hidden bg-canvas md:my-2 md:mr-2 md:rounded-lg md:border md:border-panel ${(sidebarOpen && !overlaid) || railed ? "" : "md:ml-2"}`}
        >
          {children}
          {!settings && (narrow || (railed && !docked)) && <PlanInvitation place="foot" />}
        </main>
      </div>
      <CommandKeys shell={shell} />
      <IssueCommandHost />
      <CreateIssueDialog draft={draft} onClose={() => setDraft(null)} />
      <CommandPalette open={palette} onOpenChange={setPalette} />
      <HelpDialog open={help} onClose={() => setHelp(false)} />
    </ShellContext>
  );
}
