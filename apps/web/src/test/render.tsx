import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import type { ReactNode } from "react";
import { WorkspaceProvider } from "@/features/workspace/context";
import { directory, ids } from "./fixtures";

export const testClient = () =>
  new QueryClient({
    defaultOptions: { queries: { retry: false }, mutations: { retry: false } },
  });

/** What a screen inside the fixture workspace needs around it. */
export function InWorkspace({ client, children }: { client: QueryClient; children: ReactNode }) {
  const workspace = { id: ids.ws, slug: "acme", name: "Acme" };
  const session = {
    account: { id: ids.me, email: "ada@acme.test", name: "Ada" },
    workspaces: [workspace],
  };
  return (
    <QueryClientProvider client={client}>
      <WorkspaceProvider current={workspace} directory={directory} session={session}>
        {children}
      </WorkspaceProvider>
    </QueryClientProvider>
  );
}
