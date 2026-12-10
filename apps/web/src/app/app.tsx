import { QueryClientProvider } from "@tanstack/react-query";
import { RouterProvider } from "@tanstack/react-router";
import { Toaster } from "@/components/ui/sonner";
import { reportRoutesFrom } from "@/features/error-reporting/report";
import { forgetPerson, onSignOutElsewhere } from "@/features/session/forget";
import { forgetUndo } from "@/features/undo/store";
import { createQueryClient } from "./query-client";
import { createAppRouter } from "./router";

const queryClient = createQueryClient(() => {
  // A session that ended elsewhere: forget its data and ask again.
  if (router.state.location.pathname === "/sign-in") return;
  const next = router.state.location.href;
  // An invitation survives: this may be the first visit from its mail.
  forgetPerson({ keepInvitation: true });
  queryClient.clear();
  void router.navigate({ to: "/sign-in", search: { next } });
});
const router = createAppRouter(queryClient);
// Reports name the screen by its pattern, never by the address shown.
reportRoutesFrom(() => router.state.matches.at(-1)?.fullPath ?? "/");
// Signed out in another tab, which has cleared the storage: this one clears its memory.
onSignOutElsewhere(async () => {
  forgetUndo();
  const { pathname } = router.state.location;
  // A page that is signing in stays.
  if (pathname !== "/sign-in" && pathname !== "/link") await router.navigate({ to: "/sign-in" });
  queryClient.clear();
});

export function App() {
  return (
    <QueryClientProvider client={queryClient}>
      <RouterProvider router={router} />
      <Toaster position="bottom-right" />
    </QueryClientProvider>
  );
}
