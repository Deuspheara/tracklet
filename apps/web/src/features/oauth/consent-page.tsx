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
import { t } from "@/i18n";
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
      <AuthCard title={t("oauth.title")}>
        {asked.error ? (
          <Problem>{errorMessage(asked.error)}</Problem>
        ) : (
          <p className="text-fg-tertiary">{t("common.loading")}</p>
        )}
      </AuthCard>
    );
  }
  const workspace = chosen ?? r.workspaces[0]?.id;
  const busy = approve.isPending || deny.isPending || approve.isSuccess || deny.isSuccess;
  const failed = approve.error ?? deny.error;
  return (
    <AuthCard title={t("oauth.titleNamed", { client: r.client_name })}>
      <p className="text-fg-secondary">
        {/* One sentence to translate, with the two names set apart wherever they fall in it. */}
        {t("oauth.asks")
          .split(/(\{client\}|\{origin\})/)
          .map((part) =>
            part === "{client}" || part === "{origin}" ? (
              <span key={part} className="font-medium text-fg">
                {part === "{client}" ? r.client_name : appOrigin(r.domain)}
              </span>
            ) : (
              part
            ),
          )}
      </p>
      {r.document_host && (
        <p className="text-fg-tertiary">{t("oauth.publishedBy", { host: r.document_host })}</p>
      )}
      {!r.verified && <p className="text-left text-warn">{t("oauth.unverified")}</p>}
      <ul aria-label={t("oauth.able")} className="flex w-full flex-col gap-1.5 text-left">
        {scopeLines(r.scopes).map((line) => (
          <li key={line} className="text-fg-secondary">
            · {line}
          </li>
        ))}
      </ul>
      {r.kind === "assistant" && (
        <p className="text-left text-fg-tertiary">{t("oauth.agentRules")}</p>
      )}
      {r.workspaces.length === 0 ? (
        <Problem>{t("oauth.noWorkspace")}</Problem>
      ) : (
        <label className="flex w-full flex-col gap-1.5 text-left text-fg-tertiary">
          {t("nav.workspace")}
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
        {t("oauth.connect")}
      </button>
      <button
        type="button"
        className="font-medium text-fg-tertiary"
        disabled={busy}
        onClick={() => deny.mutate({ path: { request } })}
      >
        {t("common.cancel")}
      </button>
    </AuthCard>
  );
}
