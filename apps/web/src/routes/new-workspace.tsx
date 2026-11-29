import { createFileRoute, useNavigate } from "@tanstack/react-router";
import { NewWorkspacePage } from "@/features/auth/new-workspace-page";
import { requireSession } from "@/features/session/require-session";

export const Route = createFileRoute("/new-workspace")({
  beforeLoad: ({ context }) => requireSession(context.queryClient),
  component: NewWorkspace,
});

function NewWorkspace() {
  const navigate = useNavigate();
  return (
    <NewWorkspacePage
      onCreated={(slug) => void navigate({ to: "/$slug/my-issues", params: { slug } })}
      onCancel={() => void navigate({ to: "/" })}
    />
  );
}
