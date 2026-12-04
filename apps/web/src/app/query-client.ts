import { MutationCache, QueryCache, QueryClient } from "@tanstack/react-query";
import { toast } from "sonner";
import { errorMessage, errorStatus } from "@/api/errors";
import { share, staleTimeOf } from "@/api/freshness";
import { reportError } from "@/features/error-reporting/report";

/**
 * Server data lives here and nowhere else. The event stream says when it changed
 * (`features/workspace/live`): while it is connected, what it covers stays current until it
 * says otherwise (`api/freshness`), so returning to a tab or a screen asks nothing.
 */
export function createQueryClient(onSignedOut: () => void): QueryClient {
  const handle = (error: unknown) => {
    if (errorStatus(error) === 401) onSignedOut();
    // Refusals are answers; anything else thrown while reading or writing is a bug of the page.
    reportError(error, true);
  };
  return new QueryClient({
    queryCache: new QueryCache({ onError: handle }),
    mutationCache: new MutationCache({
      onError: (error, _variables, _context, mutation) => {
        handle(error);
        if (!mutation.meta?.quiet) toast.error(errorMessage(error));
      },
    }),
    defaultOptions: {
      queries: {
        staleTime: (query) => staleTimeOf(query.queryKey),
        structuralSharing: share,
        // A refusal will be refused again; only unreachable or failing servers are retried.
        retry: (failures, error) => {
          const status = errorStatus(error) ?? 0;
          return failures < 2 && (status === 0 || status >= 500);
        },
      },
    },
  });
}
