import { createFileRoute, redirect } from "@tanstack/react-router";

export const Route = createFileRoute("/$slug/settings/")({
  beforeLoad: ({ params }) => {
    throw redirect({ to: "/$slug/settings/preferences", params });
  },
});
