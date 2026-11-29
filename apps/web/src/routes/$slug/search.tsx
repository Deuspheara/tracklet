import { createFileRoute } from "@tanstack/react-router";
import { z } from "zod";
import { SearchPage } from "@/features/search/search-page";

export const Route = createFileRoute("/$slug/search")({
  validateSearch: z.object({ q: z.string().optional().catch(undefined) }),
  component: Search,
});

function Search() {
  return <SearchPage words={Route.useSearch().q} />;
}
