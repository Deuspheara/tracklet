import { createFileRoute, redirect } from "@tanstack/react-router";
import { requireSession } from "@/features/session/require-session";

/** A mailed link to an issue, which does not say its workspace: the first one is asked. */
export const Route = createFileRoute("/open/$identifier")({
  beforeLoad: async ({ context, params }) => {
    const session = await requireSession(context.queryClient);
    const first = session.workspaces[0];
    if (!first) throw redirect({ to: "/" });
    throw redirect({
      to: "/$slug/issue/$identifier",
      params: { slug: first.slug, identifier: params.identifier },
    });
  },
});
