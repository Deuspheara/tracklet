import type { QueryClient } from "@tanstack/react-query";
import { createRootRouteWithContext, Link, Outlet } from "@tanstack/react-router";
import { errorMessage } from "@/api/errors";
import { EmptyState } from "@/components/tracklet/empty-state";
import { Button } from "@/components/ui/button";

export const Route = createRootRouteWithContext<{ queryClient: QueryClient }>()({
  component: Outlet,
  notFoundComponent: () => (
    <EmptyState title="There is no such page">
      <Link to="/" className="text-link underline">
        Go to your issues
      </Link>
    </EmptyState>
  ),
  errorComponent: ({ error, reset }) => (
    <EmptyState title="Something went wrong">
      <p className="mb-3">{errorMessage(error)}</p>
      <Button variant="outline" onClick={() => window.location.reload() ?? reset()}>
        Reload
      </Button>
    </EmptyState>
  ),
});
