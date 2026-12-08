# Connect Sentry to Tracklet

Turn a Sentry issue into a Tracklet issue, by hand or from an alert rule, and keep their statuses
in step.

This page is about connecting a workspace to Sentry. Tracklet's own error reports are another
matter: [`sentry.md`](sentry.md).

## Before you start

- **The server needs a Sentry integration.** Its operator sets it up once: see "Sentry" in
  [`deploy/README.md`](../deploy/README.md). Without it, Settings, Connections, Sentry says the
  server is not set up.
- You need to be an admin of the Tracklet workspace, and allowed to install integrations in your
  Sentry organisation.

## Connect

1. In Tracklet, open **Settings**, **Connections**, **Sentry**.
2. Press **Connect an account**.
3. In Sentry, choose the organisation and accept the installation. Sentry sends you back to
   Tracklet.

Start from Tracklet. An installation started in Sentry stays unverified and does nothing.

## Choose projects for each team

A team takes **no** Sentry project until you choose. On the same page, under **Teams**, tick the
projects each team takes. Sentry can create or link issues only in a team that takes the Sentry
issue's project. A new Sentry project is missing from the list until Tracklet reads it: press
**Sync now**.

Everyone in your Sentry organisation can use the actions below, including people with no
Tracklet account. The projects you tick are the limit of what they can reach.

## Create or link an issue from Sentry

On a Sentry issue, use the Tracklet integration's issue link:

- **Create:** type the team key (such as `ENG`), a title and, if you like, a description. The
  issue starts in the team's first unstarted status. Creating twice from the same Sentry issue
  gives the same Tracklet issue.
- **Link:** type the identifier of an existing issue (such as `ENG-12`).

The Tracklet issue shows a link to the Sentry issue.

## Create issues from an alert rule

In a Sentry **issue alert** rule, add the action **Create a Tracklet issue**:

| Field | What to type |
|---|---|
| Tracklet team key | required, such as `ENG` |
| Labels | optional, comma-separated names of labels the team has |
| Priority | optional: None, Urgent, High, Medium or Low |

Each Sentry issue gets one Tracklet issue. If it is already created or linked, the alert changes
nothing. Metric alerts are not taken.

When an alert cannot be used (for example, the team does not take that project), Tracklet records
why. On the connection, open **skipped** to read the latest reasons.

## How statuses follow each other

| When | Then |
|---|---|
| A Tracklet issue is done | its Sentry issues are resolved, whether created or linked |
| A done Tracklet issue is reopened | its resolved Sentry issues are unresolved |
| A Sentry issue is resolved | the Tracklet issue **created** from it is done |
| A Sentry issue is unresolved or regresses | the Tracklet issue **created** from it, if done, is reopened |
| A Tracklet issue is canceled, or a Sentry issue is ignored | nothing |

An issue you only linked never changes status because of Sentry.

## Disconnect

Press **Disconnect** on the connection, then check in Sentry that the integration is uninstalled.
Links already on issues stay. If the integration is uninstalled in Sentry first, Tracklet shows
that access was removed; press **Connect again**.

## What is not yet confirmed

Everything above is built and tested against a stand-in for Sentry. Against the real Sentry
(trial plan, December 2026), connecting, choosing a project, creating an issue from a Sentry issue
and creating one from an alert have been seen to work. Not yet confirmed there:

- statuses following each other, in either direction;
- the link to the Tracklet issue appearing in Sentry for an issue made by an alert;
- anything on Sentry's free plan.
