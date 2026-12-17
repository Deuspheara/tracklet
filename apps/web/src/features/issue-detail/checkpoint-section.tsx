/** Where people, agents mostly, stand on an issue, with the proof they give (TRK-445). */

import type { IssueCheckpointNote } from "@/api/generated";
import { useWorkspace } from "@/features/workspace/context";
import { userName } from "@/features/workspace/lookups";
import { t } from "@/i18n";
import { ago } from "@/lib/dates";
import { Section } from "./section";

export function CheckpointSection({ checkpoints }: { checkpoints: IssueCheckpointNote[] }) {
  if (checkpoints.length === 0) return null;
  return (
    <Section title={t("issue.checkpoints")}>
      {checkpoints.map((c) => (
        <Checkpoint key={c.id} checkpoint={c} />
      ))}
    </Section>
  );
}

/** All of it is what its author says: plain text, and links that are shown whole, never loaded. */
function Checkpoint({ checkpoint }: { checkpoint: IssueCheckpointNote }) {
  const { lookups } = useWorkspace();
  const texts = [
    [t("issue.checkpointNext"), checkpoint.next],
    [t("issue.checkpointTests"), checkpoint.tests],
    [t("issue.checkpointNotVerified"), checkpoint.not_verified],
  ].filter(([, text]) => text);
  const links = [
    [t("issue.checkpointPr"), checkpoint.pr_url],
    [t("issue.checkpointCapture"), checkpoint.capture_url],
  ].filter(([, url]) => url?.startsWith("https://"));
  return (
    <article className="px-2 py-2">
      <p className="text-xs text-fg-tertiary">
        {userName(lookups, checkpoint.user_id)} · {ago(checkpoint.updated_at)}
      </p>
      <p className="whitespace-pre-wrap break-words text-fg">{checkpoint.step}</p>
      {texts.length + links.length > 0 && (
        <dl className="mt-1 grid grid-cols-[auto_minmax(0,1fr)] gap-x-3 gap-y-1">
          {texts.map(([label, text]) => (
            <div key={label} className="contents">
              <dt className="text-fg-tertiary">{label}</dt>
              <dd className="whitespace-pre-wrap break-words text-fg-secondary">{text}</dd>
            </div>
          ))}
          {links.map(([label, url]) => (
            <div key={label} className="contents">
              <dt className="text-fg-tertiary">{label}</dt>
              <dd className="break-all">
                <a
                  href={url}
                  target="_blank"
                  rel="noreferrer"
                  className="text-fg-secondary underline hover:text-fg"
                >
                  {url}
                </a>
              </dd>
            </div>
          ))}
        </dl>
      )}
    </article>
  );
}
