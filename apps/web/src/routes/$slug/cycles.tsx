import { createFileRoute } from "@tanstack/react-router";
import { CyclesPage } from "@/features/cycles/cycles-page";

export const Route = createFileRoute("/$slug/cycles")({ component: () => <CyclesPage /> });
