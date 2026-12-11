import { createFileRoute, useNavigate } from "@tanstack/react-router";
import { NewWorkspacePage } from "@/features/auth/new-workspace-page";
import { requireSession } from "@/features/session/require-session";
import { t } from "@/i18n";
import { useTitle } from "@/lib/use-title";

export const Route = createFileRoute("/new-workspace")({
  beforeLoad: ({ context }) => requireSession(context.queryClient),
  component: NewWorkspace,
});

function NewWorkspace() {
  useTitle(t("chrome.title.newWorkspace"));
  const navigate = useNavigate();
  return (
    <NewWorkspacePage
      onCreated={(slug) => void navigate({ to: "/$slug/my-issues", params: { slug } })}
      onCancel={() => void navigate({ to: "/" })}
    />
  );
}
