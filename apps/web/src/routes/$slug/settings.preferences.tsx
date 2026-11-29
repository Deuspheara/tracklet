import { createFileRoute } from "@tanstack/react-router";
import { PreferencesPage } from "@/features/settings/preferences-page";

export const Route = createFileRoute("/$slug/settings/preferences")({ component: PreferencesPage });
