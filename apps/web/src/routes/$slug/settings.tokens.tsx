import { createFileRoute } from "@tanstack/react-router";
import { TokensPage } from "@/features/settings/integrations/tokens-page";

export const Route = createFileRoute("/$slug/settings/tokens")({ component: TokensPage });
