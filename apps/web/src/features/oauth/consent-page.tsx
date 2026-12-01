/** The consent screen an app sends a person to (`/oauth/authorize` redirects here): who asks,
 * where the answer goes, what it may do, in which workspace. Agreeing or refusing sends the
 * browser back to the app with the server's answer. */
import { useMutation, useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { errorMessage } from "@/api/errors";
import {
  approveConsentRequestMutation,
  denyConsentRequestMutation,
  getConsentRequestOptions,
} from "@/api/generated/@tanstack/react-query.gen";
import { AUTH_BUTTON, AUTH_FIELD, AuthCard, Problem } from "@/features/auth/auth-card";
import { appOrigin, scopeLines } from "./scopes";

export function ConsentPage({
  request,
  go = (url) => window.location.assign(url),
}: {
  request: string;
  /** Leaves for the app's address (replaced in tests). */
  go?: (url: string) => void;
}) {
  const asked = useQuery({
    ...getConsentRequestOptions({ path: { request } }),
    retry: false,
    meta: { quiet: true },
  });
  const [chosen, setChosen] = useState<string | undefined>();
  const approve = useMutation({
    ...approveConsentRequestMutation(),
    meta: { quiet: true },
    onSuccess: (done) => go(done.redirect_to),
  });
  const deny = useMutation({
    ...denyConsentRequestMutation(),
    meta: { quiet: true },
    onSuccess: (done) => go(done.redirect_to),
  });
  const r = asked.data;
  if (!r) {
    return (
      <AuthCard title="Connect an app">
        {asked.error ? (
          <Problem>{errorMessage(asked.error)}</Problem>
        ) : (
          <p className="text-fg-tertiary">Loading...</p>
        )}
      </AuthCard>
    );
  }
  const workspace = chosen ?? r.workspaces[0]?.id;
  const busy = approve.isPending || deny.isPending || approve.isSuccess || deny.isSuccess;
  const failed = approve.error ?? deny.error;
  return (
    <AuthCard title={`Connect ${r.client_name}`}>
      <p className="text-fg-secondary">
        <span className="font-medium text-fg">{r.client_name}</span> wants to use Tracklet as you.
        It will be sent back to <span className="font-medium text-fg">{appOrigin(r.domain)}</span>.
      </p>
      {r.document_host && (
        <p className="text-fg-tertiary">Its description is published by {r.document_host}.</p>
      )}
      {!r.verified && (
        <p className="text-left text-warn">
          Nothing vouches for this app. Connect it only if you started this from the app yourself.
        </p>
      )}
      <ul aria-label="It will be able to" className="flex w-full flex-col gap-1.5 text-left">
        {scopeLines(r.scopes).map((line) => (
          <li key={line} className="text-fg-secondary">
            · {line}
          </li>
        ))}
      </ul>
      {r.kind === "assistant" && (
        <p className="text-left text-fg-tertiary">
          Its changes follow the workspace's agent rules: some wait for your approval.
        </p>
      )}
      {r.workspaces.length === 0 ? (
        <Problem>You are not in any workspace this app could use.</Problem>
      ) : (
        <label className="flex w-full flex-col gap-1.5 text-left text-fg-tertiary">
          Workspace
          <select
            className={AUTH_FIELD}
            value={workspace}
            onChange={(e) => setChosen(e.target.value)}
          >
            {r.workspaces.map((w) => (
              <option key={w.id} value={w.id}>
                {w.name}
              </option>
            ))}
          </select>
        </label>
      )}
      <Problem>{failed ? errorMessage(failed) : undefined}</Problem>
      <button
        type="button"
        className={AUTH_BUTTON}
        disabled={busy || !workspace}
        onClick={() =>
          workspace && approve.mutate({ path: { request }, body: { workspace_id: workspace } })
        }
      >
        Connect
      </button>
      <button
        type="button"
        className="font-medium text-fg-tertiary"
        disabled={busy}
        onClick={() => deny.mutate({ path: { request } })}
      >
        Cancel
      </button>
    </AuthCard>
  );
}
