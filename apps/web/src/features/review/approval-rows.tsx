/** What agents wait to do, one line each; the whole request opens under its line. */

import {
  Archive,
  ArrowRight,
  ChevronRight,
  Ellipsis,
  Link2,
  MessageCircle,
  Pencil,
  SquarePlus,
  Trash2,
} from "lucide-react";
import { useId, useRef, useState } from "react";
import { errorMessage, errorStatus } from "@/api/errors";
import { BeforeAfter, named } from "@/components/tracklet/before-after";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { Input } from "@/components/ui/input";
import { useDecide } from "@/features/settings/agents/approval-card";
import {
  ApprovalInput,
  type Edits,
  editable,
  edited,
  fixed,
} from "@/features/settings/agents/approval-input";
import {
  type Approval,
  batchOffer,
  canBatch,
  reason,
  sentence,
} from "@/features/settings/agents/words";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { until } from "@/lib/dates";
import { others, request, sameAs } from "./request";

type Common = { batch: number; onDecided: () => void };

export function ApprovalRows({ approvals, ...common }: Common & { approvals: Approval[] }) {
  const groups = new Map<string, Approval[]>();
  for (const approval of approvals) {
    const key = sameAs(approval);
    groups.set(key, [...(groups.get(key) ?? []), approval]);
  }
  return (
    <ul aria-label={t("review.agents")}>
      {[...groups].map(([key, same]) => {
        const [first] = same;
        if (!first) return null;
        return same.length > 1 ? (
          <Same key={key} approvals={same} first={first} {...common} />
        ) : (
          <ApprovalRow key={first.id} approval={first} {...common} />
        );
      })}
    </ul>
  );
}

const ICONS: Record<string, typeof Pencil> = {
  comment: MessageCircle,
  move_state: ArrowRight,
  relate_issues: Link2,
  unrelate_issues: Link2,
  link_pr_to_issue: Link2,
  archive_issue: Archive,
  archive_document: Archive,
  delete_issue: Trash2,
};

const icon = (tool: string) =>
  ICONS[tool] ?? (/^(create|post|add)_/.test(tool) ? SquarePlus : Pencil);

const LINE =
  "mx-2 my-px flex min-h-10.5 items-center gap-2 rounded-(--radius-item) pr-2 pl-2.5 hover:bg-row-hover";
// On a phone a line holds the request alone: opening it shows the buttons.
const BUTTONS = "flex w-40 shrink-0 justify-end gap-1 max-sm:hidden";
const UNDER = "mr-2 mb-2 ml-13 max-sm:ml-2";

/** The part of a line that opens it: what is asked. */
function Head({
  approval,
  open,
  count,
  onToggle,
  toggle,
}: {
  approval: Approval;
  open: boolean;
  count?: number;
  onToggle: () => void;
  toggle?: React.Ref<HTMLButtonElement>;
}) {
  const { verb, identifier, title } = request(approval);
  const Icon = icon(approval.tool);
  const removes = approval.effect === "destructive";
  return (
    <button
      ref={toggle}
      type="button"
      aria-expanded={open}
      onClick={onToggle}
      className="ui-button flex min-w-0 flex-1 items-center gap-2 self-stretch rounded-(--radius-item) py-2 text-left font-medium text-fg"
    >
      <ChevronRight
        size={16}
        aria-hidden="true"
        className={`shrink-0 text-fg-quaternary ${open ? "rotate-90" : ""}`}
      />
      <Icon
        size={16}
        aria-hidden="true"
        className={`shrink-0 ${removes ? "text-danger" : "text-fg-tertiary"}`}
      />
      {verb && (
        <span className={`shrink-0 sm:min-w-28 ${removes ? "text-danger" : ""}`}>{verb}</span>
      )}
      {/* Kept when empty on a wide screen, so that titles start in one column. */}
      {verb && (
        <span
          className={`w-16 shrink-0 font-mono text-xs font-normal text-fg-meta ${identifier ? "" : "max-sm:hidden"}`}
        >
          {identifier}
        </span>
      )}
      <span className={`min-w-0 ${open ? "break-words" : "truncate"}`}>{title}</span>
      {count && (
        <span className="shrink-0 rounded-full border border-subtle px-1.5 text-xs font-normal text-fg-meta">
          ×{count}
        </span>
      )}
    </button>
  );
}

/** When a request lapses, in a column of its own. */
function Expiry({ at }: { at?: number }) {
  return (
    <span className="mr-1 shrink-0 text-xs text-fg-tertiary max-md:hidden">
      {at !== undefined && t("agentSettings.expires", { time: until(at) })}
    </span>
  );
}

/** Identical requests: nothing is decided before they are open, one by one. */
function Same({
  approvals,
  first,
  ...common
}: Common & { approvals: Approval[]; first: Approval }) {
  const [open, setOpen] = useState(false);
  const toggle = useRef<HTMLButtonElement>(null);
  const look = () => {
    setOpen(true);
    toggle.current?.focus();
  };
  return (
    <li>
      <div className={`${LINE} ${open ? "bg-row-hover" : ""}`}>
        <Head
          approval={first}
          open={open}
          count={approvals.length}
          onToggle={() => setOpen(!open)}
          toggle={toggle}
        />
        {/* The first to lapse; the column holds when the group is open. */}
        <Expiry at={open ? undefined : Math.min(...approvals.map((a) => a.expires_at))} />
        {open ? (
          <div className="w-40 shrink-0 max-sm:hidden" />
        ) : (
          <div className={BUTTONS}>
            {!first.hidden && (
              <Button size="sm" variant="outline" aria-expanded={false} onClick={look}>
                {t("agentSettings.approve")}
              </Button>
            )}
            <Button size="sm" variant="ghost" aria-expanded={false} onClick={look}>
              {t("agentSettings.reject")}
            </Button>
          </div>
        )}
      </div>
      {open && (
        <ul className="ml-6 max-sm:ml-3">
          {approvals.map((approval) => (
            <ApprovalRow key={approval.id} approval={approval} {...common} />
          ))}
        </ul>
      )}
    </li>
  );
}

function ApprovalRow({ approval, batch, onDecided }: Common & { approval: Approval }) {
  const { directory } = useWorkspace();
  const { decide, send } = useDecide(approval.id, onDecided);
  const [open, setOpen] = useState(false);
  const [refusing, setRefusing] = useState(false);
  const [why, setWhy] = useState("");
  // Null while the arguments are not open.
  const [edits, setEdits] = useState<Edits | null>(null);
  const toggle = useRef<HTMLButtonElement>(null);
  const hint = useId();
  const { input, diff, hidden } = approval;
  const said = request(approval);
  const forSomeone =
    approval.requested_for !== directory.me.user_id && approval.requested_name
      ? `${t("agentSettings.for", { name: approval.requested_name })} · `
      : "";
  const offered = batchOffer(batch);
  // What is edited is approved alone.
  const batched = !hidden && !edits && offered > 0 && canBatch(approval);
  const approve = () =>
    send({ approve: true, input: input && edits ? edited(input, edits) : undefined });
  const keep = () => {
    setRefusing(false);
    toggle.current?.focus();
  };
  // Without arguments of a tool we know, the server's own lines say what is asked.
  const fields = said.verb && input ? others(approval, said) : null;

  return (
    <li>
      <div className={`${LINE} ${open ? "bg-row-hover" : ""}`}>
        <Head
          approval={approval}
          open={open}
          onToggle={() => {
            setOpen(!open);
            setEdits(null);
          }}
          toggle={toggle}
        />
        <Expiry at={approval.expires_at} />
        {/* Once the request is open or being refused, the buttons are under the line. */}
        {open || refusing ? (
          <div className="w-40 shrink-0 max-sm:hidden" />
        ) : (
          <div className={BUTTONS}>
            {/* Nobody approves what they cannot read; refusing it is allowed. */}
            {!hidden && (
              <Button size="sm" variant="outline" disabled={decide.isPending} onClick={approve}>
                {t("agentSettings.approve")}
              </Button>
            )}
            <Button
              size="sm"
              variant="ghost"
              disabled={decide.isPending}
              onClick={() => setRefusing(true)}
            >
              {t("agentSettings.reject")}
            </Button>
          </div>
        )}
      </div>

      {open && (
        <div
          className={`${UNDER} flex flex-col gap-2 rounded-(--radius-card) border border-subtle bg-raised px-3.5 py-3`}
        >
          <p className="text-xs text-fg-tertiary">{sentence(`${forSomeone}${reason(approval)}`)}</p>
          {edits && input ? (
            <>
              {fixed(input).map(([name, value]) => (
                <p key={name} className="break-words text-xs text-fg-secondary">
                  {named(name)}: {JSON.stringify(value)}
                </p>
              ))}
              <ApprovalInput input={input} edits={edits} onChange={setEdits} />
            </>
          ) : (
            <>
              {!hidden && !!diff?.length && (
                <BeforeAfter compact changes={diff} created={approval.tool === "create_issue"} />
              )}
              {fields ? (
                fields.length > 0 && (
                  <dl className="flex flex-col gap-1.5">
                    {fields.map(([name, value]) => (
                      <div key={name} className="flex gap-2.5 max-sm:flex-col max-sm:gap-0.5">
                        <dt className="w-24 shrink-0 text-xs leading-5 text-fg-tertiary">
                          {named(name)}
                        </dt>
                        <dd className="max-h-40 min-w-0 overflow-y-auto whitespace-pre-wrap break-words text-fg">
                          {value}
                        </dd>
                      </div>
                    ))}
                  </dl>
                )
              ) : (
                <p className="whitespace-pre-wrap break-words text-fg">{said.rest}</p>
              )}
            </>
          )}
          {!refusing && (
            <div className="mt-1 flex flex-wrap items-center gap-1.5">
              {!hidden && (
                <Button size="sm" disabled={decide.isPending} onClick={approve}>
                  {t("agentSettings.approve")}
                </Button>
              )}
              {!hidden && input && editable(input).length > 0 && (
                <Button
                  size="sm"
                  variant="outline"
                  disabled={decide.isPending}
                  onClick={() => setEdits(edits ? null : {})}
                >
                  {edits ? t("common.cancel") : t("agentSettings.edit")}
                </Button>
              )}
              <Button
                size="sm"
                variant="ghost"
                disabled={decide.isPending}
                onClick={() => setRefusing(true)}
              >
                {t("agentSettings.reject")}
              </Button>
              {batched && (
                <DropdownMenu>
                  <DropdownMenuTrigger
                    aria-label={t("review.more")}
                    disabled={decide.isPending}
                    className="ui-button ml-auto flex size-7 items-center justify-center rounded-full text-fg-tertiary hover:bg-popover-hover hover:text-fg"
                  >
                    <Ellipsis size={16} />
                  </DropdownMenuTrigger>
                  <DropdownMenuContent align="end" className="w-auto max-w-80">
                    <DropdownMenuItem onClick={() => send({ approve: true, batch: offered })}>
                      {t("review.batch", { count: offered })}
                    </DropdownMenuItem>
                  </DropdownMenuContent>
                </DropdownMenu>
              )}
            </div>
          )}
        </div>
      )}

      {refusing && (
        <form
          className={`${UNDER} flex flex-wrap items-center gap-1.5`}
          onSubmit={(e) => {
            e.preventDefault();
            send({ approve: false, reason: why.trim() || undefined });
          }}
        >
          <Input
            id={hint}
            autoFocus
            aria-label={t("agentSettings.reason")}
            placeholder={t("review.reasonHint")}
            maxLength={1000}
            value={why}
            onChange={(e) => setWhy(e.target.value)}
            onKeyDown={(e) => e.key === "Escape" && keep()}
            className="h-7 min-w-0 flex-1 basis-60 max-sm:basis-full"
          />
          <Button type="submit" size="sm" variant="outline" disabled={decide.isPending}>
            {t("review.refuse")}
          </Button>
          <Button size="sm" variant="ghost" onClick={keep}>
            {t("common.cancel")}
          </Button>
        </form>
      )}

      {decide.error && errorStatus(decide.error) !== 404 && (
        <p role="alert" className={`${UNDER} text-xs text-danger`}>
          {errorMessage(decide.error)}
        </p>
      )}
    </li>
  );
}
