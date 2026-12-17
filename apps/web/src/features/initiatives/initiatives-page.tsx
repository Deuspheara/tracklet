/** Every initiative by status, each under its parent, with how it is doing. */

import { Link, useNavigate, useSearch } from "@tanstack/react-router";
import { Plus, Target } from "lucide-react";
import { Fragment, useState } from "react";
import { errorMessage } from "@/api/errors";
import { insert, useWrite } from "@/api/records";
import { Avatar, NoAvatar } from "@/components/tracklet/avatar";
import { EmptyState } from "@/components/tracklet/empty-state";
import { Field, TextInput } from "@/components/tracklet/form";
import { ProgressBar } from "@/components/tracklet/progress";
import { StatusIcon } from "@/components/tracklet/status-icon";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogTitle } from "@/components/ui/dialog";
import { HealthLabel } from "@/features/projects/health-label";
import { healthOf, percent } from "@/features/projects/status";
import { PageHeader } from "@/features/shell/page-header";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { formatDay } from "@/lib/dates";
import { colorFor } from "@/lib/palette";
import { outline, STATUSES, statusOf } from "./model";
import { type Initiative, useInitiatives } from "./queries";

export function InitiativesPage() {
  const { initiatives, isPending, error } = useInitiatives();
  const [status, setStatus] = useState<number | null>(null);
  // The address may ask for the dialog, as the command menu does.
  const asked = useSearch({ strict: false }) as { new?: boolean };
  const navigate = useNavigate();
  const [writing, setWriting] = useState(false);
  const creating = writing || !!asked.new;
  const setCreating = (open: boolean) => {
    setWriting(open);
    if (!open && asked.new) void navigate({ to: ".", search: {}, replace: true });
  };
  const shown = initiatives.filter((i) => status === null || i.status === status);

  return (
    <>
      <PageHeader
        crumbs={[t("nav.initiatives")]}
        actions={
          <Button size="sm" variant="outline" onClick={() => setCreating(true)}>
            <Plus /> {t("initiatives.new")}
          </Button>
        }
      />
      <fieldset className="flex min-w-0 shrink-0 gap-1 overflow-x-auto border-b border-subtle px-6 py-2 max-sm:px-3">
        <legend className="sr-only">{t("field.status")}</legend>
        {[{ stored: null, label: t("initiatives.all") }, ...STATUSES].map((s) => (
          <button
            key={s.label}
            type="button"
            aria-pressed={status === s.stored}
            onClick={() => setStatus(s.stored)}
            className="shrink-0 whitespace-nowrap rounded-md px-2.5 py-1 text-xs font-medium text-fg-tertiary hover:text-fg aria-pressed:bg-control-active aria-pressed:text-fg"
          >
            {s.label}
          </button>
        ))}
      </fieldset>
      <div className="min-h-0 flex-1 overflow-y-auto">
        {error && (
          <EmptyState title={t("initiatives.loadFailed")}>{errorMessage(error)}</EmptyState>
        )}
        {!isPending && !error && shown.length === 0 && (
          <EmptyState title={t("initiatives.empty")} icon={<Target size={32} strokeWidth={1.25} />}>
            {t("initiatives.emptyNote")}
          </EmptyState>
        )}
        {/* Under "All" the list is headed by status; each keeps its nesting within a heading. */}
        <ul aria-label={t("nav.initiatives")}>
          {(status === null ? STATUSES : [statusOf(status)]).map((of) => {
            const rows = outline(shown.filter((i) => statusOf(i.status).stored === of.stored));
            if (rows.length === 0) return null;
            return (
              <Fragment key={of.stored}>
                {status === null && (
                  <li className="flex h-9 items-center gap-2 bg-group px-6 font-medium text-fg-secondary">
                    <StatusIcon kind={of.kind} />
                    {of.label} <span className="text-fg-tertiary">{rows.length}</span>
                  </li>
                )}
                {rows.map(({ depth, node }) => (
                  <Row key={node.id} initiative={node} depth={depth} />
                ))}
              </Fragment>
            );
          })}
        </ul>
      </div>
      {creating && <CreateDialog onClose={() => setCreating(false)} />}
    </>
  );
}

function Row({ initiative: i, depth }: { initiative: Initiative; depth: number }) {
  const { slug, lookups } = useWorkspace();
  const owner = i.owner_id ? lookups.users.get(i.owner_id) : undefined;
  const { done, total } = i.progress;
  return (
    <li>
      <Link
        to="/$slug/initiative/$id"
        params={{ slug, id: i.id }}
        className="flex h-11 items-center gap-3 border-b border-subtle px-6 row-band max-sm:pr-3"
        style={{ paddingLeft: 24 + depth * 24 }}
      >
        <Target size={15} className="shrink-0" style={{ color: i.color }} aria-hidden />
        <span className="w-60 min-w-0 truncate font-medium text-fg max-lg:flex-1">{i.name}</span>
        <span className="min-w-0 flex-1 truncate text-xs text-fg-tertiary max-lg:hidden">
          {i.summary}
        </span>
        {i.health !== null && (
          <span className="shrink-0 max-md:hidden">
            <HealthLabel health={healthOf(i.health)} />
          </span>
        )}
        {owner ? <Avatar name={owner.name} /> : <NoAvatar />}
        <span className="w-16 shrink-0 text-right text-xs text-fg-meta max-sm:hidden">
          {i.target_date !== null ? formatDay(i.target_date) : "—"}
        </span>
        <span className="w-20 shrink-0 text-right text-xs text-fg-tertiary max-sm:hidden">
          {t("initiatives.projectCount", { count: i.projectIds.length })}
        </span>
        <span className="shrink-0 max-sm:hidden">
          <ProgressBar percent={percent(done, total)} />
        </span>
      </Link>
    </li>
  );
}

function CreateDialog({ onClose }: { onClose: () => void }) {
  const { slug, me } = useWorkspace();
  const { write, isPending } = useWrite();
  const navigate = useNavigate();
  const [name, setName] = useState("");
  const [summary, setSummary] = useState("");

  const create = async () => {
    const id = crypto.randomUUID();
    await write(
      insert(
        "initiative",
        {
          name: name.trim(),
          summary: summary.trim(),
          description: "",
          status: 0,
          owner_id: me,
          color: colorFor(name),
        },
        id,
      ),
    );
    void navigate({ to: "/$slug/initiative/$id", params: { slug, id } });
  };

  return (
    <Dialog open onOpenChange={(open) => !open && onClose()}>
      <DialogContent showCloseButton={false} className="gap-3 p-5 sm:max-w-md">
        <DialogTitle>{t("initiatives.new")}</DialogTitle>
        <form
          className="flex flex-col gap-3"
          onSubmit={(e) => {
            e.preventDefault();
            // The mutation reports why; the form stays.
            create().catch(() => {});
          }}
        >
          <Field label={t("common.name")}>
            {(id) => (
              <TextInput
                id={id}
                autoFocus
                maxLength={120}
                value={name}
                onChange={(e) => setName(e.target.value)}
              />
            )}
          </Field>
          <Field label={t("projects.summary")}>
            {(id) => (
              <TextInput id={id} value={summary} onChange={(e) => setSummary(e.target.value)} />
            )}
          </Field>
          <div className="mt-1 flex justify-end gap-2">
            <Button type="button" variant="outline" onClick={onClose}>
              {t("common.cancel")}
            </Button>
            <Button type="submit" disabled={!name.trim() || isPending}>
              {t("initiatives.create")}
            </Button>
          </div>
        </form>
      </DialogContent>
    </Dialog>
  );
}
