import { createFileRoute } from "@tanstack/react-router";
import { ConnectPage } from "@/features/settings/connect/connect-page";

export const Route = createFileRoute("/$slug/settings/connect")({ component: ConnectPage });
