/**
 * Deleting one's account (TRK-172): what goes and what stays, each workspace's fate, then a code
 * mailed to the account's address and the deletion, which signs this browser out. The server
 * decides everything shown; the words follow its public "Deleting your account" page.
 */

import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { useState } from "react";
import { toast } from "sonner";
import { errorMessage } from "@/api/errors";
import type { DeletionPreview } from "@/api/generated";
import {
  deleteAccountMutation,
  getAccountDeletionOptions,
  requestAccountDeletionCodeMutation,
} from "@/api/generated/@tanstack/react-query.gen";
import { TextInput } from "@/components/tracklet/form";
import { List, Row, Section } from "@/components/tracklet/page";
import { Button, buttonVariants } from "@/components/ui/button";
import { useLeave } from "@/features/session/session";
import { t } from "@/i18n";
import { SettingsPage } from "../settings-page";
import {
  BLOCKER_TEXT,
  blocker,
  failureOf,
  goesText,
  outcomeText,
  soloWorkspaces,
} from "./deletion";

export function DeleteAccountPage() {
  const preview = useQuery({ ...getAccountDeletionOptions(), staleTime: 0 });
  return (
    <SettingsPage
      title={t("profile.delete")}
      crumbs={[t("settings.profile")]}
      description={t("admin.delete.description")}
    >
      {preview.data ? (
        <Deletion preview={preview.data} />
      ) : (
        <p className={preview.error ? "text-danger" : "text-fg-tertiary"}>
          {preview.error ? errorMessage(preview.error) : t("common.loading")}
        </p>
      )}
    </SettingsPage>
  );
}

function Deletion({ preview }: { preview: DeletionPreview }) {
  const client = useQueryClient();
  const leave = useLeave();
  const [ticked, setTicked] = useState<Set<string>>(new Set());
  const [sent, setSent] = useState(false);
  const [code, setCode] = useState("");
  const [problem, setProblem] = useState<string | null>(null);
  const send = useMutation({ ...requestAccountDeletionCodeMutation(), meta: { quiet: true } });
  const remove = useMutation({ ...deleteAccountMutation(), meta: { quiet: true } });
  const stop = blocker(preview, ticked);
  const goes = goesText(preview.goes);
  const solo = soloWorkspaces(preview);

  const sendCode = () => {
    setProblem(null);
    send.mutate(
      {},
      {
        onSuccess: () => setSent(true),
        onError: (error) => setProblem(failureOf(error).message),
      },
    );
  };
  const deleteNow = () => {
    setProblem(null);
    remove.mutate(
      {
        body: {
          code: code.trim(),
          delete_workspaces: solo.filter((w) => ticked.has(w.id)).map((w) => w.id),
        },
      },
      {
        onSuccess: async () => {
          // The answer cleared the session cookie.
          await leave();
          toast.success(t("admin.delete.done"));
        },
        onError: (error) => {
          const failure = failureOf(error);
          setProblem(failure.message);
          // A refusal says what holds now; the page shows that instead.
          if (failure.preview) {
            client.setQueryData(getAccountDeletionOptions().queryKey, failure.preview);
          }
        },
      },
    );
  };

  return (
    <>
      <Section title={t("admin.delete.goes")}>
        <ul className="list-disc space-y-1 pl-5 text-fg-secondary">
          <li>{t("admin.delete.goes.account", { email: preview.email })}</li>
          <li>
            {goes
              ? t("admin.delete.goes.signedInList", { list: goes })
              : t("admin.delete.goes.signedIn")}
          </li>
          <li>{t("admin.delete.goes.mails")}</li>
          <li>{t("admin.delete.goes.personal")}</li>
        </ul>
      </Section>
      <Section title={t("admin.delete.stays")}>
        <p className="text-fg-secondary">
          {t("admin.delete.stays.text", { name: preview.deleted_name })}
        </p>
      </Section>
      <Section title={t("admin.delete.workspaces")}>
        <List empty={t("admin.delete.workspaces.empty")}>
          {preview.workspaces.map((w) => (
            <Row key={w.id} className="justify-between">
              <div className="min-w-0 flex-1 basis-64">
                <p className="font-medium text-fg">{w.name}</p>
                <p
                  className={
                    w.outcome === "leave"
                      ? "text-xs text-fg-tertiary"
                      : "text-xs font-medium text-fg-secondary"
                  }
                >
                  {outcomeText(w)}
                </p>
              </div>
              {w.outcome === "handover_needed" && (
                <Link
                  to="/$slug/settings/members"
                  params={{ slug: w.slug }}
                  className={buttonVariants({ variant: "outline", size: "sm" })}
                >
                  {t("admin.delete.chooseOwner")}
                </Link>
              )}
              {w.outcome === "deleted_with_you" && preview.workspace_deletion_supported && (
                <label className="flex items-center gap-1.5 text-fg-secondary">
                  <input
                    type="checkbox"
                    className="accent-brand"
                    checked={ticked.has(w.id)}
                    onChange={() => {
                      const next = new Set(ticked);
                      if (!next.delete(w.id)) next.add(w.id);
                      setTicked(next);
                    }}
                  />
                  {t("admin.delete.withAccount", { name: w.name })}
                </label>
              )}
            </Row>
          ))}
        </List>
      </Section>
      <Section
        title={t("admin.delete.confirm")}
        description={t("admin.delete.confirm.description", { email: preview.email })}
      >
        {stop && (
          <p role="status" className="font-medium text-fg">
            {BLOCKER_TEXT[stop]}
          </p>
        )}
        <div className="flex flex-wrap items-center gap-3">
          <Button variant="outline" disabled={!!stop || send.isPending} onClick={sendCode}>
            {send.isPending
              ? t("admin.delete.sending")
              : sent
                ? t("admin.delete.sendNew")
                : t("admin.delete.send")}
          </Button>
        </div>
        {sent && (
          <form
            className="flex flex-wrap items-center gap-3"
            onSubmit={(e) => {
              e.preventDefault();
              if (code.trim()) deleteNow();
            }}
          >
            <TextInput
              aria-label={t("admin.delete.code")}
              autoComplete="one-time-code"
              inputMode="numeric"
              placeholder="123456"
              className="w-40 text-center font-mono tracking-widest"
              value={code}
              onChange={(e) => setCode(e.target.value)}
            />
            <Button
              type="submit"
              variant="destructive"
              disabled={!!stop || !code.trim() || remove.isPending}
            >
              {remove.isPending ? t("admin.delete.deleting") : t("profile.delete")}
            </Button>
          </form>
        )}
        {problem && (
          <p role="alert" className="text-danger">
            {problem}
          </p>
        )}
      </Section>
    </>
  );
}
