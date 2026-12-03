import { QueryClientProvider } from "@tanstack/react-query";
import { RouterProvider } from "@tanstack/react-router";
import { Toaster } from "@/components/ui/sonner";
import { reportRoutesFrom } from "@/features/error-reporting/report";
import { createQueryClient } from "./query-client";
import { createAppRouter } from "./router";

const queryClient = createQueryClient(() => {
  // A session that ended elsewhere: forget its data and ask again.
  if (router.state.location.pathname === "/sign-in") return;
  const next = router.state.location.href;
  queryClient.clear();
  void router.navigate({ to: "/sign-in", search: { next } });
});
const router = createAppRouter(queryClient);
// Reports name the screen by its pattern, never by the address shown.
reportRoutesFrom(() => router.state.matches.at(-1)?.fullPath ?? "/");

export function App() {
  return (
    <QueryClientProvider client={queryClient}>
      <RouterProvider router={router} />
      <Toaster position="bottom-right" />
    </QueryClientProvider>
  );
}
