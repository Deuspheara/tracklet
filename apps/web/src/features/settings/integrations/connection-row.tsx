/** One connection of any connector: its standing, what it reads, what it skipped, sync now, connect
 * again, remove. */

import { cn } from "cn";
import { ChevronRight } from "lucide-react";
import { useState } from "react";
import { errorMessage } from "@/api/errors";
import { ConfirmButton } from "@/components/tracklet/form";
import { Row } from "@/components/tracklet/page";
import { Button } from "@/components/ui/button";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { ago } from "@/lib/dates";
import { done, useAdminAction } from "../admin-api";
import {
  type Connection,
  resourceMany,
  standing,
  summary,
  type Tone,
  type Words,
} from "./github-app-status";

const TONES: Record<Tone, string> = {
  good: "text-fg-secondary",
  quiet: "text-fg-tertiary",
  bad: "text-danger",
};

/** How a connector shows its connections. */
export type Shown = {
  /** Its id, in addresses. */
  provider: string;
  /** Its name, in sentences. */
  name: string;
  words: Words;
  /** Where one resource is seen at the provider; `{}` stands for its name. */
  url: string | null;
  /** Whether it reads on its own, so that a sync can be asked for. */
  syncs: boolean;
  /** Names to show for resources whose id is not one (Slack's channels). */
  labels?: Record<string, string>;
};

const capital = (word: string) => word.charAt(0).toUpperCase() + word.slice(1);

export function ConnectionRow({
  connection,
  shown,
  reconnect,
  connecting,
}: {
  connection: Connection;
  shown: Shown;
  /** Connect again, where the server can. */
  reconnect?: () => void;
  connecting: boolean;
}) {
  const { id: ws } = useWorkspace();
  const [listed, setListed] = useState(false);
  const [seeSkipped, setSeeSkipped] = useState(false);
  const path = `/workspaces/${ws}/integrations/${encodeURIComponent(shown.provider)}/${connection.id}`;
  const sync = useAdminAction(ws, () => done("POST", `${path}/sync`));
  const disconnect = useAdminAction(ws, () => done("DELETE", path));
  const { label, tone } = standing(connection);
  const failed = sync.error ?? disconnect.error;
  const resources = connection.repositories;
  const skipped = connection.skipped;
  const many = capital(resourceMany(shown.words));
  return (
    <Row>
      <div className="min-w-0 flex-1 basis-64">
        <p className="font-medium text-fg">
          {connection.account} <span className={cn("text-xs", TONES[tone])}>{label}</span>
        </p>
        <p className="text-xs text-fg-tertiary">{summary(connection, Date.now(), shown.words)}</p>
        {resources.length > 0 && (
          <button
            type="button"
            aria-expanded={listed}
            onClick={() => setListed(!listed)}
            className="-ml-1 flex items-center gap-1 rounded-full px-1 text-xs text-fg-tertiary hover:bg-row-hover hover:text-fg"
          >
            <ChevronRight size={12} className={cn(listed && "rotate-90")} aria-hidden />
            {many}
          </button>
        )}
        {skipped.length > 0 && (
          <button
            type="button"
            aria-expanded={seeSkipped}
            onClick={() => setSeeSkipped(!seeSkipped)}
            className="-ml-1 flex items-center gap-1 rounded-full px-1 text-xs text-warn hover:bg-row-hover"
          >
            <ChevronRight size={12} className={cn(seeSkipped && "rotate-90")} aria-hidden />
            {t("integrations.row.skipped", { count: skipped.length })}
          </button>
        )}
        {connection.problem && <p className="text-xs text-danger">{connection.problem}</p>}
        {failed && (
          <p role="alert" className="text-xs text-danger">
            {errorMessage(failed)}
          </p>
        )}
      </div>
      {connection.revoked
        ? reconnect && (
            <Button variant="outline" size="sm" disabled={connecting} onClick={reconnect}>
              {t("integrations.row.connectAgain")}
            </Button>
          )
        : shown.syncs && (
            <Button
              variant="outline"
              size="sm"
              disabled={sync.isPending}
              onClick={() => sync.mutate(undefined)}
            >
              {t("integrations.row.syncNow")}
            </Button>
          )}
      <ConfirmButton
        title={t("integrations.row.disconnectTitle", { account: connection.account })}
        description={t("integrations.row.disconnectDescription", { name: shown.name })}
        confirm={t("integrations.row.disconnect")}
        onConfirm={() => disconnect.mutate(undefined)}
        trigger={(open) => (
          <Button variant="destructive" size="sm" onClick={open}>
            {t("integrations.row.disconnect")}
          </Button>
        )}
      />
      {seeSkipped && skipped.length > 0 && (
        <ul
          aria-label={t("integrations.row.skippedBy", { account: connection.account })}
          className="flex w-full flex-col border-t border-subtle pt-1"
        >
          {skipped.map((item) => (
            <li key={`${item.at}-${item.what}`} className="px-1 py-1 text-xs">
              <span className="text-fg-secondary">{item.what}</span>
              <span className="text-fg-tertiary"> · {ago(item.at)}</span>
              <p className="text-warn">{item.problem}</p>
            </li>
          ))}
        </ul>
      )}
      {listed && (
        <ul
          aria-label={t("integrations.row.resourcesOf", { many, account: connection.account })}
          className="flex w-full flex-col border-t border-subtle pt-1"
        >
          {resources.map((resource) => (
            <li key={resource}>
              {shown.url ? (
                <a
                  href={shown.url.replace("{}", resource)}
                  target="_blank"
                  rel="noreferrer"
                  className="block rounded-full px-1 py-1 font-mono text-xs text-fg-secondary hover:bg-row-hover"
                >
                  {shown.labels?.[resource] ? `#${shown.labels[resource]}` : resource}
                </a>
              ) : (
                <span className="block px-1 py-1 font-mono text-xs text-fg-secondary">
                  {shown.labels?.[resource] ? `#${shown.labels[resource]}` : resource}
                </span>
              )}
            </li>
          ))}
        </ul>
      )}
    </Row>
  );
}
