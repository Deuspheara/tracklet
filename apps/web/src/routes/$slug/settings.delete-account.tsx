import { createFileRoute } from "@tanstack/react-router";
import { DeleteAccountPage } from "@/features/settings/delete-account/delete-account-page";

export const Route = createFileRoute("/$slug/settings/delete-account")({
  component: DeleteAccountPage,
});
