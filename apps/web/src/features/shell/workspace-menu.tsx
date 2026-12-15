/** The workspace name at the top of the sidebar: switch workspace, theme, sign out. */

import { Link } from "@tanstack/react-router";
import { Check, ChevronDown, CreditCard, LogOut, Settings, UserPlus } from "lucide-react";
import { WorkspaceMark } from "@/components/tracklet/logo";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { useSignOut } from "@/features/session/session";
import { useBillingStatus } from "@/features/settings/billing/account";
import { setTheme, type ThemeChoice, useTheme } from "@/features/theme/theme";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";

const THEMES: { value: ThemeChoice; label: string }[] = [
  { value: "dark", label: t("theme.dark") },
  { value: "light", label: t("theme.light") },
  { value: "system", label: t("theme.system") },
];

export function WorkspaceMenu({ compact = false }: { compact?: boolean }) {
  const { directory, session, slug } = useWorkspace();
  const theme = useTheme();
  const signOut = useSignOut();
  const billing = useBillingStatus().data;
  return (
    <DropdownMenu>
      <DropdownMenuTrigger
        aria-label={
          compact ? t("rail.workspace", { name: directory.name || "Tracklet" }) : undefined
        }
        className="flex min-w-0 items-center gap-1.5 rounded-md p-1 hover:bg-row-hover"
      >
        <WorkspaceMark />
        {!compact && (
          <>
            <span className="truncate font-medium text-fg">{directory.name || "Tracklet"}</span>
            <ChevronDown size={12} className="shrink-0 text-fg-meta" aria-hidden />
          </>
        )}
      </DropdownMenuTrigger>
      <DropdownMenuContent
        align={compact ? "end" : "start"}
        side={compact ? "right" : "bottom"}
        className="w-60"
      >
        <DropdownMenuGroup>
          <DropdownMenuLabel>{session.account.email}</DropdownMenuLabel>
          {session.workspaces.map((w) => (
            <DropdownMenuItem key={w.id} render={<Link to="/$slug" params={{ slug: w.slug }} />}>
              <span className="truncate">{w.name}</span>
              {w.slug === slug && (
                <Check size={14} className="ml-auto" aria-label={t("workspace.current")} />
              )}
            </DropdownMenuItem>
          ))}
        </DropdownMenuGroup>
        <DropdownMenuSeparator />
        <DropdownMenuGroup>
          <DropdownMenuLabel>{t("theme.label")}</DropdownMenuLabel>
          <DropdownMenuRadioGroup value={theme} onValueChange={(v) => setTheme(v as ThemeChoice)}>
            {THEMES.map((choice) => (
              <DropdownMenuRadioItem key={choice.value} value={choice.value}>
                {choice.label}
              </DropdownMenuRadioItem>
            ))}
          </DropdownMenuRadioGroup>
        </DropdownMenuGroup>
        <DropdownMenuSeparator />
        <DropdownMenuItem render={<Link to="/$slug/settings/preferences" params={{ slug }} />}>
          <Settings size={14} />
          {t("nav.settings")}
        </DropdownMenuItem>
        {billing?.enabled && billing.sells && (
          <DropdownMenuItem render={<Link to="/$slug/settings/billing" params={{ slug }} />}>
            <CreditCard size={14} />
            {t("billing.menu")}
            <span aria-hidden className="paid-dot ml-auto" />
          </DropdownMenuItem>
        )}
        <DropdownMenuItem render={<Link to="/$slug/settings/members" params={{ slug }} />}>
          <UserPlus size={14} />
          {t("nav.invite")}
        </DropdownMenuItem>
        <DropdownMenuItem onClick={() => signOut()}>
          <LogOut size={14} />
          {t("session.signOut")}
        </DropdownMenuItem>
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
