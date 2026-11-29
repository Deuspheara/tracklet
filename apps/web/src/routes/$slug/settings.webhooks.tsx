import { createFileRoute } from "@tanstack/react-router";
import { WebhooksPage } from "@/features/settings/integrations/webhooks-page";

export const Route = createFileRoute("/$slug/settings/webhooks")({ component: WebhooksPage });
