import type { QueryClient } from "@tanstack/react-query";
import {
  createRootRouteWithContext,
  type ErrorComponentProps,
  Link,
  Outlet,
} from "@tanstack/react-router";
import { useEffect } from "react";
import { errorMessage } from "@/api/errors";
import { EmptyState } from "@/components/tracklet/empty-state";
import { Button } from "@/components/ui/button";
import { reportError } from "@/features/error-reporting/report";

export const Route = createRootRouteWithContext<{ queryClient: QueryClient }>()({
  component: Outlet,
  notFoundComponent: () => (
    <EmptyState title="There is no such page">
      <Link to="/" className="text-link underline">
        Go to your issues
      </Link>
    </EmptyState>
  ),
  errorComponent: ScreenError,
});

/** A screen that could not be shown: said, and reported (the app stopped there). */
function ScreenError({ error, reset }: ErrorComponentProps) {
  useEffect(() => reportError(error, false), [error]);
  return (
    <EmptyState title="Something went wrong">
      <p className="mb-3">{errorMessage(error)}</p>
      <Button variant="outline" onClick={() => window.location.reload() ?? reset()}>
        Reload
      </Button>
    </EmptyState>
  );
}
