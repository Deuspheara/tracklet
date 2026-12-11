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
import { t } from "@/i18n";

export const Route = createRootRouteWithContext<{ queryClient: QueryClient }>()({
  component: Outlet,
  notFoundComponent: () => (
    <EmptyState title={t("chrome.noPage")}>
      <Link to="/" className="text-link underline">
        {t("chrome.goToIssues")}
      </Link>
    </EmptyState>
  ),
  errorComponent: ScreenError,
});

/** A screen that could not be shown: said, and reported (the app stopped there). */
function ScreenError({ error, reset }: ErrorComponentProps) {
  useEffect(() => reportError(error, false), [error]);
  return (
    <EmptyState title={t("chrome.wentWrong")}>
      <p className="mb-3">{errorMessage(error)}</p>
      <Button variant="outline" onClick={() => window.location.reload() ?? reset()}>
        {t("chrome.reload")}
      </Button>
    </EmptyState>
  );
}
