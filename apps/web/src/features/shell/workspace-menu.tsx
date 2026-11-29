/** The workspace name at the top of the sidebar: switch workspace, theme, sign out. */
import { Link } from "@tanstack/react-router";
import { Check, ChevronDown, LogOut, Settings, UserPlus } from "lucide-react";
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
import { setTheme, type ThemeChoice, useTheme } from "@/features/theme/theme";
import { useWorkspace } from "@/features/workspace/context";

const THEMES: { value: ThemeChoice; label: string }[] = [
  { value: "dark", label: "Dark" },
  { value: "light", label: "Light" },
  { value: "system", label: "System" },
];

export function WorkspaceMenu() {
  const { directory, session, slug } = useWorkspace();
  const theme = useTheme();
  const signOut = useSignOut();
  return (
    <DropdownMenu>
      <DropdownMenuTrigger className="flex min-w-0 items-center gap-1.5 rounded-md p-1 hover:bg-row-hover">
        <WorkspaceMark />
        <span className="truncate font-medium text-fg">{directory.name || "Tracklet"}</span>
        <ChevronDown size={12} className="shrink-0 text-fg-meta" aria-hidden />
      </DropdownMenuTrigger>
      <DropdownMenuContent align="start" className="w-60">
        <DropdownMenuGroup>
          <DropdownMenuLabel>{session.account.email}</DropdownMenuLabel>
          {session.workspaces.map((w) => (
            <DropdownMenuItem key={w.id} render={<Link to="/$slug" params={{ slug: w.slug }} />}>
              <span className="truncate">{w.name}</span>
              {w.slug === slug && <Check size={14} className="ml-auto" aria-label="Current" />}
            </DropdownMenuItem>
          ))}
        </DropdownMenuGroup>
        <DropdownMenuSeparator />
        <DropdownMenuGroup>
          <DropdownMenuLabel>Theme</DropdownMenuLabel>
          <DropdownMenuRadioGroup value={theme} onValueChange={(v) => setTheme(v as ThemeChoice)}>
            {THEMES.map((t) => (
              <DropdownMenuRadioItem key={t.value} value={t.value}>
                {t.label}
              </DropdownMenuRadioItem>
            ))}
          </DropdownMenuRadioGroup>
        </DropdownMenuGroup>
        <DropdownMenuSeparator />
        <DropdownMenuItem render={<Link to="/$slug/settings/preferences" params={{ slug }} />}>
          <Settings size={14} />
          Settings
        </DropdownMenuItem>
        <DropdownMenuItem render={<Link to="/$slug/settings/members" params={{ slug }} />}>
          <UserPlus size={14} />
          Invite people
        </DropdownMenuItem>
        <DropdownMenuItem onClick={() => signOut()}>
          <LogOut size={14} />
          Sign out
        </DropdownMenuItem>
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
