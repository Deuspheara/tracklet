/** A running team plan, for the workspace's admins: its seats and who holds them. */

import { useMutation } from "@tanstack/react-query";
import { useState } from "react";
import { errorMessage, errorStatus } from "@/api/errors";
import type { TeamBillingStatus } from "@/api/generated";
import {
  billingTeamGiveSeatMutation,
  billingTeamPortalMutation,
  billingTeamSeatsMutation,
  billingTeamTakeSeatMutation,
} from "@/api/generated/@tanstack/react-query.gen";
import { Avatar } from "@/components/tracklet/avatar";
import { TextInput } from "@/components/tracklet/form";
import { List, Row, Section, Setting } from "@/components/tracklet/page";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogDescription, DialogTitle } from "@/components/ui/dialog";
import { Switch } from "@/components/ui/switch";
import { useWorkspace } from "@/features/workspace/context";
import { locale, t } from "@/i18n";
import { useLast } from "@/lib/use-last";
import { refusal } from "./account";
import { monthly } from "./price";
import { SeatCount, seatsIn } from "./seat-count";

const day = (seconds: number) =>
  new Intl.DateTimeFormat(locale(), { dateStyle: "long" }).format(seconds * 1000);

/** A list longer than this gets a search field. */
const SEARCHED = 8;

export function TeamPlan({ team, onChange }: { team: TeamBillingStatus; onChange: () => void }) {
  const { id, directory, me } = useWorkspace();
  const path = { workspace_id: id };
  const [search, setSearch] = useState("");
  const [typed, setTyped] = useState(String(team.seats));
  const [asked, setAsked] = useState<number | null>(null);
  const shown = useLast(asked);

  // Whatever the answer, what is shown may no longer be true.
  const settled = { meta: { quiet: true }, onSettled: onChange };
  const give = useMutation({ ...billingTeamGiveSeatMutation(), ...settled });
  const take = useMutation({ ...billingTeamTakeSeatMutation(), ...settled });
  const change = useMutation({
    ...billingTeamSeatsMutation(),
    ...settled,
    // The number is the old one until the bank's confirmation is in.
    onSuccess: ({ pay_url }, { body }) => setTyped(String(pay_url ? team.seats : body.seats)),
  });
  const portal = useMutation({
    ...billingTeamPortalMutation(),
    meta: { quiet: true },
    onSuccess: ({ url }) => window.location.assign(url),
  });

  // Guests included; agents need no seat.
  const people = directory.users
    .filter((u) => u.role != null && !u.is_agent)
    .sort((a, b) => Number(b.id === me) - Number(a.id === me));
  const holders = new Set(team.holders);
  const used = holders.size;
  const free = Math.max(team.seats - used, 0);
  const wanted = search.trim().toLowerCase();
  const found = people.filter((u) => `${u.name} ${u.email}`.toLowerCase().includes(wanted));
  const seats = seatsIn(typed);
  const tooFew = seats !== null && seats < used;
  // Seats taken off stay paid for until the period ends: beyond them, go back to that number first.
  const paid = team.paid_seats;
  const past = seats !== null && team.seats < paid && seats > paid;
  const about = () => {
    if (tooFew) return t("billing.team.belowGiven", { count: used });
    if (team.seats < paid) return t("billing.team.belowPaid", { count: paid });
    if (paid > 0 && team.seats > paid) return t("billing.team.unconfirmed");
    return t("billing.team.changing");
  };
  const asking = (to: number) => {
    if (to < team.seats) return "billing.team.ask.fewer";
    return to <= paid ? "billing.team.ask.paid" : "billing.team.ask.more";
  };
  const failedSeat = give.error ?? take.error;
  const failedChange = change.error
    ? errorStatus(change.error) === 502
      ? t("billing.error.provider")
      : errorMessage(change.error)
    : null;

  return (
    <>
      <Section title={t("billing.team.title")}>
        <List empty="">
          {[
            <Setting
              key="now"
              title={t("billing.team.perMonth", { count: team.seats, total: monthly(team.seats) })}
              description={
                team.paid_until == null
                  ? t("billing.team.unpaid")
                  : t("billing.team.paidUntil", { date: day(team.paid_until) })
              }
            >
              <Button
                variant="outline"
                disabled={portal.isPending || portal.isSuccess}
                onClick={() => portal.mutate({ path })}
              >
                {t("billing.team.portal")}
              </Button>
            </Setting>,
            <Setting key="seats" title={t("billing.team.seats")} description={about()}>
              <form
                className="flex gap-2"
                onSubmit={(e) => {
                  e.preventDefault();
                  if (seats && seats !== team.seats && !tooFew && !past) setAsked(seats);
                }}
              >
                <SeatCount value={typed} onChange={setTyped} />
                <Button
                  type="submit"
                  disabled={change.isPending || !seats || seats === team.seats || tooFew || past}
                >
                  {t("billing.team.change")}
                </Button>
              </form>
            </Setting>,
          ]}
        </List>
        {change.data?.pay_url && (
          <p role="status" className="text-fg-secondary">
            {t("billing.team.confirmPayment")}{" "}
            <a
              href={change.data.pay_url}
              target="_blank"
              rel="noreferrer"
              className="font-medium text-brand underline"
            >
              {t("billing.team.confirmPayment.link")}
            </a>
          </p>
        )}
        {failedChange && (
          <p role="alert" className="text-danger">
            {failedChange}
          </p>
        )}
        {portal.error && (
          <p role="alert" className="text-danger">
            {refusal(portal.error, "portal")}
          </p>
        )}
      </Section>

      <Section
        title={t("billing.team.members")}
        description={
          free
            ? t("billing.team.given", { count: used, seats: team.seats })
            : t("billing.team.full", { count: team.seats })
        }
      >
        {people.length > SEARCHED && (
          <TextInput
            aria-label={t("admin.members.search")}
            placeholder={t("admin.members.searchPlaceholder")}
            value={search}
            onChange={(e) => setSearch(e.target.value)}
          />
        )}
        <List empty={t("admin.members.noMatch")}>
          {found.map((user) => {
            const holds = holders.has(user.id);
            return (
              <Row key={user.id}>
                <Avatar name={user.name} size={28} />
                <div className="min-w-0 flex-1">
                  <p className="truncate font-medium text-fg">{user.name}</p>
                  <p className="truncate text-xs text-fg-tertiary">{user.email}</p>
                </div>
                <Switch
                  aria-label={t("billing.team.seatOf", { name: user.name })}
                  checked={holds}
                  disabled={(!holds && !free) || give.isPending || take.isPending}
                  onCheckedChange={(on) => {
                    give.reset();
                    take.reset();
                    const member = { path: { ...path, account_id: user.id } };
                    if (on) give.mutate(member);
                    else take.mutate(member);
                  }}
                />
              </Row>
            );
          })}
        </List>
        {failedSeat && (
          <p role="alert" className="text-danger">
            {errorMessage(failedSeat)}
          </p>
        )}
      </Section>

      <Dialog open={asked !== null} onOpenChange={(open) => !open && setAsked(null)}>
        <DialogContent showCloseButton={false} className="gap-3 p-5 sm:max-w-md">
          {shown !== null && (
            <>
              <DialogTitle>{t("billing.team.ask", { count: shown })}</DialogTitle>
              <DialogDescription>{t(asking(shown), { total: monthly(shown) })}</DialogDescription>
              <div className="mt-1 flex justify-end gap-2">
                <Button variant="outline" onClick={() => setAsked(null)}>
                  {t("common.cancel")}
                </Button>
                <Button
                  onClick={() => {
                    setAsked(null);
                    change.mutate({ path, body: { seats: shown } });
                  }}
                >
                  {t("billing.team.change")}
                </Button>
              </div>
            </>
          )}
        </DialogContent>
      </Dialog>
    </>
  );
}
