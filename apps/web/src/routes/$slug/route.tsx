import { useSuspenseQuery } from "@tanstack/react-query";
import { createFileRoute, notFound, Outlet, redirect } from "@tanstack/react-router";
import { getDirectoryOptions } from "@/api/generated/@tanstack/react-query.gen";
import { requireSession } from "@/features/session/require-session";
import { sessionQuery } from "@/features/session/session";
import { AppShell } from "@/features/shell/app-shell";
import { WorkspaceProvider } from "@/features/workspace/context";

/** Everything inside one workspace: signed in, directory loaded, shell around the page. */
export const Route = createFileRoute("/$slug")({
  beforeLoad: async ({ context, params, location }) => {
    const session = await requireSession(context.queryClient);
    const workspace = session.workspaces.find((w) => w.slug === params.slug);
    if (!workspace) throw notFound();
    if (location.pathname.replace(/\/$/, "") === `/${params.slug}`) {
      throw redirect({ to: "/$slug/my-issues", params });
    }
    return { workspace };
  },
  loader: ({ context }) =>
    context.queryClient.ensureQueryData(
      getDirectoryOptions({ path: { ws: context.workspace.id } }),
    ),
  component: WorkspaceLayout,
});

function WorkspaceLayout() {
  const { workspace } = Route.useRouteContext();
  const { data: directory } = useSuspenseQuery(getDirectoryOptions({ path: { ws: workspace.id } }));
  const { data: session } = useSuspenseQuery(sessionQuery());
  return (
    // Switching workspace starts the shell afresh.
    <WorkspaceProvider
      key={workspace.id}
      current={workspace}
      directory={directory}
      session={session}
    >
      <AppShell>
        <Outlet />
      </AppShell>
    </WorkspaceProvider>
  );
}
