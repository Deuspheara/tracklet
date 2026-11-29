import { createFileRoute, redirect } from "@tanstack/react-router";

export const Route = createFileRoute("/$slug/members")({
  beforeLoad: ({ params }) => {
    throw redirect({ to: "/$slug/settings/members", params });
  },
});
