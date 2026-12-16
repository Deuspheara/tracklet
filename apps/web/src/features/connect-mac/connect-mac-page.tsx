/** Asks before signing the Mac app in: nothing is sent without a click. */
import { useMutation, useQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { useState } from "react";
import { errorMessage } from "@/api/errors";
import { createAppGrantMutation } from "@/api/generated/@tanstack/react-query.gen";
import { AUTH_BUTTON, AuthCard, Problem } from "@/features/auth/auth-card";
import { sessionQuery } from "@/features/session/session";
import { t } from "@/i18n";
import { appAddress } from "./grant";

const AWAY = "mt-3 font-medium text-fg-tertiary hover:text-fg";

export function ConnectMacPage({ challenge }: { challenge: string }) {
  const session = useQuery(sessionQuery());
  const [cancelled, setCancelled] = useState(false);
  const connect = useMutation({
    ...createAppGrantMutation(),
    meta: { quiet: true },
    onSuccess: ({ code }) => window.location.assign(appAddress(code)),
  });

  if (connect.data) {
    return (
      <AuthCard title={t("connectMac.done.title")}>
        <p className="text-fg-tertiary">{t("connectMac.done.text")}</p>
        <a href={appAddress(connect.data.code)} className="mt-3 text-link underline">
          {t("connectMac.done.again")}
        </a>
      </AuthCard>
    );
  }
  if (cancelled) {
    return (
      <AuthCard title={t("connectMac.cancelled.title")}>
        <p className="text-fg-tertiary">{t("connectMac.cancelled.text")}</p>
        <Link to="/" className={AWAY}>
          {t("connectMac.cancelled.web")}
        </Link>
      </AuthCard>
    );
  }
  return (
    <AuthCard title={t("connectMac.title")}>
      {session.data && (
        <p className="mb-3 break-all text-fg-secondary">{session.data.account.email}</p>
      )}
      <Problem>{connect.error ? errorMessage(connect.error) : undefined}</Problem>
      <button
        type="button"
        className={AUTH_BUTTON}
        disabled={!session.data || connect.isPending}
        onClick={() => connect.mutate({ body: { challenge } })}
      >
        {connect.isPending ? t("connectMac.connecting") : t("connectMac.confirm")}
      </button>
      <button type="button" className={AWAY} onClick={() => setCancelled(true)}>
        {t("connectMac.cancel")}
      </button>
    </AuthCard>
  );
}

export function BrokenConnectMac() {
  return (
    <AuthCard title={t("connectMac.broken.title")}>
      <p role="alert" className="text-fg-tertiary">
        {t("connectMac.broken.text")}
      </p>
    </AuthCard>
  );
}
