/** The next issue a repeat would create, for one saved or still being typed. Nothing here writes. */

import { useMutation } from "@tanstack/react-query";
import { useId, useState } from "react";
import { errorMessage } from "@/api/errors";
import type { RecurringDraft } from "@/api/generated";
import { previewRecurringMutation } from "@/api/generated/@tanstack/react-query.gen";
import { Button } from "@/components/ui/button";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { formatDay } from "@/lib/dates";

export function RepeatPreview({
  teamId,
  values,
  name,
}: {
  teamId: string;
  values: RecurringDraft;
  /** Tells the triggers apart where each saved rule has its own. */
  name?: string;
}) {
  const { id: ws, directory } = useWorkspace();
  const [open, setOpen] = useState(false);
  // The panel says itself what went wrong.
  const preview = useMutation({ ...previewRecurringMutation(), meta: { quiet: true } });
  // What creating the issue would refuse, said before it is asked. Counted as the server does.
  const unfit =
    values.title === ""
      ? t("new.needsTitle")
      : [...values.title].length > 500
        ? t("new.titleLong")
        : undefined;
  const why = useId();
  // An answer is shown only beside the values it was asked for.
  const asked = preview.variables;
  const current =
    asked?.path.team === teamId &&
    (Object.keys(values) as (keyof RecurringDraft)[]).every((k) => asked.body[k] === values[k]);
  const next = current ? preview.data?.next : undefined;

  return (
    <div className="flex flex-col items-start gap-3">
      <Button
        variant="outline"
        aria-label={name}
        aria-expanded={open}
        onClick={() => {
          preview.reset();
          setOpen(!open);
        }}
      >
        {t("automations.try")}
      </Button>
      {open && (
        <div className="flex w-full flex-col gap-3 rounded-(--radius-card) border border-subtle bg-raised p-4">
          <p className="text-xs text-fg-tertiary">{t("more.recurring.try.description")}</p>
          {unfit && (
            <p id={why} className="text-xs text-fg-secondary">
              {unfit}
            </p>
          )}
          <Button
            className="self-start aria-disabled:opacity-40"
            disabled={unfit !== undefined || preview.isPending}
            aria-describedby={unfit && why}
            focusableWhenDisabled
            onClick={() => preview.mutate({ path: { ws, team: teamId }, body: values })}
          >
            {preview.isPending ? t("common.loading") : t("automations.try.run")}
          </Button>
          <div aria-live="polite" className="flex flex-col gap-1">
            {current && preview.isError && (
              <p className="text-danger">{errorMessage(preview.error)}</p>
            )}
            {current && preview.data && !next && <p>{t("more.recurring.try.none")}</p>}
            {next && (
              <>
                <p className="font-medium wrap-anywhere text-fg">
                  {t("more.recurring.try.next", { title: next.title })}
                </p>
                <p className="text-fg-secondary">
                  {t("more.recurring.try.when", {
                    team: directory.teams.find((team) => team.id === next.team_id)?.name ?? "",
                    created: formatDay(next.created_on),
                    due: formatDay(next.due_on),
                  })}
                </p>
                <p className="text-xs text-fg-tertiary">{t("automations.try.direct")}</p>
              </>
            )}
          </div>
        </div>
      )}
    </div>
  );
}
