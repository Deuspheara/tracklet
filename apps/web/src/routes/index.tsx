import { createFileRoute, redirect } from "@tanstack/react-router";
import { requireSession } from "@/features/session/require-session";

/** The front door: on to the first workspace, or to making one. */
export const Route = createFileRoute("/")({
  beforeLoad: async ({ context }) => {
    const session = await requireSession(context.queryClient);
    const first = session.workspaces[0];
    if (!first) throw redirect({ to: "/new-workspace" });
    throw redirect({ to: "/$slug/my-issues", params: { slug: first.slug } });
  },
});
