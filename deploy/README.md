# Hosting Tracklet

One server runs everything with Docker Compose: Caddy (HTTPS), the Tracklet server, Postgres,
NATS, object storage and a backup service. Only ports 80 and 443 are open to the internet.

## What you provide
1. **A server**: Linux (x86-64 or arm64) with Docker Engine and the Compose plugin, git, at least
   2 vCPUs, 8 GB RAM to build the image on it (4 GB with swap also works, slower) and 40 GB disk.
2. **A domain** (or subdomain) whose DNS `A` record (and `AAAA`, if you use IPv6) points at the
   server. Ports 80 and 443 (TCP, and UDP 443 for HTTP/3) must reach it.
3. **SMTP credentials** from an email provider, for sign-in codes and invitations: host, port,
   username, password and a sender address the provider lets you use. Any provider with STARTTLS
   (port 587) or TLS (465) works, e.g. Postmark, Amazon SES, Mailgun, Brevo, Fastmail, or a
   Google Workspace app password. Set up SPF/DKIM there so the mails arrive.

## Install
```sh
git clone <your copy of this repository> tracklet && cd tracklet/deploy
./ctl.sh init tracklet.example.com you@example.com   # writes .env with fresh secrets
nano .env                                            # fill in the SMTP_ lines
./ctl.sh up                                          # first build takes 5 to 15 minutes
./ctl.sh test-email you@example.com                  # must arrive
```
`https://tracklet.example.com/healthz` now answers `ok`. Keep a copy of `.env` somewhere safe.
After a change to `.env` alone (the mail password, who may sign up), `./ctl.sh apply` restarts what
the change touches, without building. New code still needs `./ctl.sh upgrade`.

`SIGNUP_ALLOWED` in `.env` decides who may create an account (`init` sets it to your address).
Invited people can always sign in. Add `@yourcompany.com` to let a whole domain in; leave it
empty only if strangers may use your server.

## Background work: Temporal and the worker
GitHub App connections (and agent runs) are carried by [Temporal](https://temporal.io) and a
`worker` beside the server. The tracker works the same without them. To run them, set
`TEMPORAL=1` in `.env`, then `./ctl.sh upgrade`.

- It adds the services `temporal`, `worker` and three that run once at each start (databases,
  schema, namespace). Allow about 1 GB of memory (`temporal` is limited to 2 GB and 1 CPU).
- Temporal keeps its state in two databases of its own on the same Postgres, under a role that
  cannot connect to Tracklet's database. Backups include them; a restore puts them back and then
  starts every connection's sync again from what Tracklet's database says.
- Temporal has **no authentication**: it is reachable by these containers only. Do not publish
  its port.
- The worker uses the server's image: one program, `tracklet-server`, that runs as the server or
  as the worker. `/usr/local/bin/server` and `/usr/local/bin/worker` are links to it that pick
  the mode, or name the mode first (`tracklet-server worker --healthcheck`). Any number of
  servers and workers can run from that one image, each container with its own command.
- `ctl.sh` refuses to skip a Temporal minor version: deploy the releases in between first.
- The server mails `OPERATOR_ALERT_EMAIL` (else `SUPPORT_EMAIL`) when signals wait more than
  five minutes, the worker is silent, a connection is overdue, a webhook signature is wrong or
  the nightly comparison of payments with Stripe fails (also without Temporal). Each is mailed
  once a day while it lasts. With both unset nothing is mailed, only logged.

## The GitHub App
Connections read pull requests through a GitHub App of your own, so a lost webhook is found
again. The older per-repository webhook (Settings, GitHub) keeps working beside it.

1. On GitHub: Settings, Developer settings, GitHub Apps, **New GitHub App**.
   - Homepage URL: your `https://<domain>`.
   - **Callback URL**: `https://<domain>/api/web/integrations/github/callback`.
     Tick **Request user authorization (OAuth) during installation**.
   - Webhook: active, URL `https://<domain>/webhooks/github-app`, and a long random secret.
   - Repository permissions: **Pull requests** read and write (writing is used only for a comment
     someone approved), **Contents** read (for push events), **Metadata** read.
   - Subscribe to events: **Pull request** and **Push**.
2. Create it, then **Generate a new client secret** and **Generate a private key** (a `.pem`
   file downloads).
3. In `.env`, set all six, then `./ctl.sh upgrade`:
```sh
GITHUB_APP_ID=<App ID>
GITHUB_APP_SLUG=<the name in https://github.com/apps/<slug>>
GITHUB_APP_PRIVATE_KEY=<output of: base64 -w0 < the-key.pem>
GITHUB_APP_WEBHOOK_SECRET=<the webhook secret>
GITHUB_APP_CLIENT_ID=<Client ID>
GITHUB_APP_CLIENT_SECRET=<client secret>
```
4. In Tracklet's web app: Settings, GitHub, **Connect an account**, choose the repositories, then
   enable the teams GitHub may move.

## GitLab
Connections read merge requests with a person's GitLab sign-in, kept in the token vault (next
section), and add one webhook per project for themselves. Statuses move by the same team rules as
GitHub's (Settings, GitHub). One GitLab instance per server: gitlab.com, or your own.

1. In GitLab: Edit profile (or a group), Applications, **Add new application**.
   - Redirect URI: `https://<domain>/api/web/integrations/gitlab/callback`.
   - Confidential: yes. Scope: **api** (no narrower scope can add project webhooks).
2. In `.env`, then `./ctl.sh upgrade`:
```sh
GITLAB_URL=https://gitlab.com          # or your instance's address
GITLAB_CLIENT_ID=<Application ID>
GITLAB_CLIENT_SECRET=<Secret>
TOKEN_VAULT_KEYS_FILE=/run/tracklet-secrets/vault.keys
```
3. In Tracklet's web app: Settings, Connections, GitLab, **Connect an account**. A person connects
   the projects they maintain; webhooks need GitLab 19 or later to be signed (older self-managed
   instances: `GITLAB_UNSIGNED_HOOKS=1`, which trusts the hook's token alone and cannot tell a
   replayed delivery from a new one once it is older than 30 days).

### GitLab without an application (read-only token)
When no OAuth application may be registered on the instance, set only `GITLAB_URL` (with
`TOKEN_VAULT_KEYS_FILE` and `SECRET_KEY`). To keep OAuth connections on one instance (say
gitlab.com) and read another with tokens, leave `GITLAB_URL` and the application as they are and set
`GITLAB_TOKEN_URL` to the other instance: tokens are checked and read there, and their links point
there. A person then hands Tracklet a personal access token
that can only read: Tracklet checks it with GitLab, keeps it in the token vault, and never writes
anything at GitLab (no webhook, no comment). It reads the projects the person can see as Reporter or
more, every 15 minutes, and again whenever an agent links a merge request.

1. In GitLab: avatar, **Edit profile**, **Access tokens** (Personal access tokens), **Add new
   token**. Name it `Tracklet`, give it an expiry date (90 days, or what your instance allows), and
   tick **read_api** only. Tracklet refuses a token with `api` or any `write_*` scope.
2. Connect it, without the token appearing in a command line or a shell history:
   - as an admin of the workspace: `POST /workspaces/{id}/integrations/gitlab/token` with
     `{"token": "..."}` (signed in as yourself; API keys may not);
   - or on the server: `./ctl.sh compose run --rm --no-deps -T server --connect-token <workspace slug> gitlab`,
     then paste the token on standard input and press Enter.
3. When the token expires or is revoked, the connection shows as revoked: make a new token and
   connect again. Disconnecting in Tracklet forgets the token; revoke it in GitLab too.

## Slack
One Slack app per server, made from the manifest we ship; its bot token is kept in the token vault.
It creates issues from messages and with `/tracklet`, previews Tracklet links, posts each team's
news to the public channels an admin chooses, and sends people their own notifications once they
link their Slack account (Settings, Notifications). Channels shared with another organisation are
never offered or posted to.

1. Copy `deploy/slack/manifest.json`, replace every `tracklet.example.com` with your domain, then at
   <https://api.slack.com/apps>: **Create New App**, **From an app manifest**, paste it.
2. Under Basic Information, read the App ID, Client ID, Client Secret and Signing Secret. In `.env`,
   then `./ctl.sh upgrade`:
```sh
SLACK_CLIENT_ID=<Client ID>
SLACK_CLIENT_SECRET=<Client Secret>
SLACK_SIGNING_SECRET=<Signing Secret>
SLACK_APP_ID=<App ID>
TOKEN_VAULT_KEYS_FILE=/run/tracklet-secrets/vault.keys
```
3. Under Event Subscriptions, Slack checks the request address once the server answers it: press
   **Retry** there after the upgrade.
4. In Tracklet's web app: Settings, Connections, Slack, **Connect an account** (an admin), then
   choose each team's channels. People link themselves under Settings, Notifications.

## Microsoft Teams
One Teams bot per server. It posts each team's news to the Teams channels an admin chooses. No
token is kept per connection: the bot's own credentials are the server's. Private and shared
channels are never offered or posted to. People's own notifications and creating issues from
Teams come later (ADR 0035).

1. In the Azure portal of your own tenant (an Azure subscription is needed):
   - **App registrations**, **New registration**, with supported account types *Accounts in any
     organizational directory (multitenant)* and the redirect address (Web)
     `https://tracklet.example.com/api/web/integrations/teams/callback`. Under Certificates &
     secrets, add a **client secret**.
   - **Create a resource**, **Azure Bot**, type of app *Single Tenant*, using that app's id. Set
     its messaging endpoint to `https://tracklet.example.com/webhooks/teams/messages`, then under
     Channels add **Microsoft Teams**.
2. In `.env`, then `./ctl.sh upgrade`:
```sh
TEAMS_APP_ID=<Application (client) ID>
TEAMS_APP_SECRET=<client secret>
TEAMS_TENANT_ID=<Directory (tenant) ID of the bot's registration>
```
3. Copy `deploy/teams/manifest.json`, replace every `tracklet.example.com` with your domain and
   both `00000000-0000-0000-0000-000000000000` with the app id; zip it with two icons
   (`color.png` 192×192, `outline.png` 32×32, white on transparent). Each organisation's Teams
   admin uploads that package (Teams admin center, Manage apps, **Upload new app**), or allows
   custom apps and someone uploads it in Teams (Apps, **Manage your apps**, **Upload an app**).
4. In Tracklet's web app: Settings, Connections, Microsoft Teams, **Connect an account** (an admin,
   signing in with a work account of that organisation). Then add the Tracklet app to a team in
   Teams: its channels appear on the connection screen, and an admin chooses each Tracklet team's.

## Sentry
One Sentry integration per server, its token kept in the token vault. People in Sentry create a
Tracklet issue from a Sentry issue, or link one, in the teams that chose that Sentry project; done
in Tracklet resolves the Sentry issue, and an issue made from Sentry follows Sentry when it is
resolved or reopened. An issue alert rule can file the issue by itself, with the action
**Create a Tracklet issue** (one Tracklet issue per Sentry issue). (Tracklet's own error reports, `SENTRY_DSN` and `SENTRY_ENVIRONMENT`, are
another matter: `docs/sentry.md`.)

1. In Sentry: Settings, Developer Settings, **Create New Integration**, **Public Integration** (it
   stays unpublished: your organisation can install it).
   - Redirect URL: `https://<domain>/api/web/integrations/sentry/callback`; **Verify Install** on.
   - Webhook URL: `https://<domain>/webhooks/connectors/sentry`; **Alert Rule Action** on.
   - Permissions: Project **Read**, Issue & Event **Read & Write**, Organization **Read**,
     Alerts **Read**; webhooks: **issue**. (Changing permissions later asks each organisation's
     owner to accept them on its installation.)
   - Schema: the contents of `deploy/sentry/schema.json`.
2. From the integration's page, in `.env`, then `./ctl.sh upgrade`:
```sh
SENTRY_URL=https://sentry.io              # or your own Sentry
SENTRY_CLIENT_ID=<Client ID>
SENTRY_CLIENT_SECRET=<Client Secret>
SENTRY_APP_SLUG=<the slug in its address>
# An organisation in sentry.io's US or EU region is found by itself; nothing to set for either.
TOKEN_VAULT_KEYS_FILE=/run/tracklet-secrets/vault.keys
```
3. In Tracklet's web app: Settings, Connections, Sentry, **Connect an account** (an admin; start
   here, not from Sentry), then choose each team's Sentry projects: none is reachable before.
4. To file issues from alerts: in a Sentry project, an issue alert rule with the action
   **Create a Tracklet issue**, a team key (`ENG`) and optionally labels and a priority. The team
   must have chosen that project. An alert that cannot be filed is kept as a dead letter of the
   connection, with its reason.

## The token vault
Tokens that connectors keep (GitLab's, Slack's, Sentry's) are sealed with AES-256-GCM under the vault's own keys,
which are never in `.env` (copied by `pull_backups.sh`) or in a backup; backups leave the tokens
out, so after a restore those connections ask to be connected again.
```sh
mkdir -p deploy/secrets
echo "1:$(openssl rand -base64 32)" > deploy/secrets/vault.keys
sudo chown 65532 deploy/secrets/vault.keys && sudo chmod 0400 deploy/secrets/vault.keys
```
To change the key, add a line `2:<new key>` above the first, restart, then
`./ctl.sh compose run --rm --no-deps -T server --vault-reseal` and remove the old line. Losing the
file only means connecting again. Keep a copy apart from the backups if you want to avoid that.

## Agents
Agents act through one gate, whichever way they come: each action is previewed, checked against
the rights of the person it acts for, logged, and can be undone where Tracklet wrote it. Without
approval an agent changes at most 5 rows in a run (or with one key or connected app in an hour) and 20 an hour for
one person; anything that leaves Tracklet, such as a comment on GitHub, always waits. People
decide in the web app, Settings, **Agent actions**, where admins can also switch agents off or
require approval for every change.

**Who reaches pull requests through an agent** (reading one, linking it, commenting on it) is a
workspace rule an admin sets: members of a team GitHub is switched on for (the default), every
member, or only admins. Admins always may, guests never. It is read at each call, for runs and
MCP alike. An admin sets it in Settings, **Agent actions** (or `PUT
/workspaces/{id}/ai/settings`, `pull_request_access`: `github_teams`, `members` or `admins`).

- **Over MCP** (above), `link_pr_to_issue` goes through that gate; `get_action` says where a
  waiting one stands. The other MCP tools work as before.
- **Agent runs** started in the web app need Temporal (above) and `ANTHROPIC_API_KEY` in `.env`.
  What a run reads (issues, pull request titles and descriptions) is sent to Anthropic.

**Who may start runs.** Runs spend your `ANTHROPIC_API_KEY`. With `BILLING` unset, every member
of every workspace can start them, so set it on a server others can sign up to (below). Agents
connected over MCP use their owner's own model and are not affected.

**Credits and storage.** Off by default: nothing is limited and nothing is sold. When on, each
account has

- **AI credits** (one credit is a US cent of model cost): a monthly allowance, none without the
  plan unless you set one, plus bought packs, which carry over. A run stops before its next
  request to the model once nothing is left; the request already under way can overshoot.
- **Storage** for what it uploads. Only uploads made since this feature was installed are counted,
  and deleting an attachment frees its space; the file itself is erased 30 days later. An upload
  never attached stops counting after a day and is kept.

```
BILLING=mock                          # or stripe
BILLING_MOCK_ACCOUNTS=you@example.com # mock: who has the plan
BILLING_FREE_AI_CREDITS=0             # the defaults; change them here
BILLING_PLAN_AI_CREDITS=400
BILLING_PACK_AI_CREDITS=500
BILLING_FREE_STORAGE_MB=1024
BILLING_PLAN_STORAGE_MB=20480
BILLING_PLAN_PRICE_CENTS=900          # stripe: the least a month of the plan costs, in euro cents
BILLING_PACK_PRICE_CENTS=900          # stripe: the same for a pack
```

`mock` takes no money: the listed accounts have the plan, applied when the server starts (after a
change, `./ctl.sh upgrade`). A setting that cannot be read stops the server.

`stripe` works in **test mode only**; a live key stops the server. Set `STRIPE_SECRET_KEY`,
`STRIPE_WEBHOOK_SECRET`, `STRIPE_PRICE_PLAN` (a monthly price) and `STRIPE_PRICE_CREDITS` (a
one-time price). Prices are set in Stripe, in euros; a payment
below `BILLING_PLAN_PRICE_CENTS` or `BILLING_PACK_PRICE_CENTS`, or in another currency, gives
nothing and is logged. The offer is, per person, a
plan at 9 € a month and a pack of 500 credits at 9 €, both with VAT included (tax behaviour
*inclusive* on each price; otherwise tax is added on top). Turn on the billing portal in Stripe, and point a webhook at
`<PUBLIC_URL>/api/billing/stripe/webhook` with the events `checkout.session.completed`,
`checkout.session.async_payment_succeeded`, `customer.subscription.created`, `.updated` and
`.deleted`, `invoice.paid`, `invoice_payment.paid`, `charge.refunded`,
`charge.dispute.funds_withdrawn`, `charge.dispute.funds_reinstated` and
`charge.dispute.closed`. Without `invoice.paid`
nobody gets the plan; without `invoice_payment.paid` a chargeback on it is not noticed. A restricted key (`rk_test_…`) needs to write checkout
sessions and billing portal sessions, to read, change and cancel subscriptions, to read invoices
and void them (a declined charge for more seats), and to read invoice payments and PaymentIntents.
Before this could take
real money: live mode and taxes.

An event can be lost for good: Stripe stops retrying after three days. So once a night, from 02:00
UTC, the server lists Stripe's subscriptions, their paid invoices and the last 35 days of paid
checkouts, and applies what is missing. It gives what was paid for. It takes a plan away only for
a subscription that is canceled or unpaid, and takes nothing from a list it could not read whole.
It does not look for lost refunds or chargebacks.

A person has one subscription at a time: a new payment page closes the one before, and none is
opened while a subscription runs, unpaid ones included; after a failed payment the button leads to
the billing portal. The plan and each monthly allowance start once the invoice is paid. A
chargeback on a month of the plan suspends it until the chargeback is won or a later month is paid;
a lost chargeback cancels the subscription it was on. A refund or a chargeback takes back the share of a pack's credits that was
refunded, as far as they are not spent yet: the balance never goes below zero for it, and a won
chargeback gives back what was taken. A refunded month of the plan keeps the plan until the
subscription is cancelled in Stripe.

`STRIPE_PRICE_PLAN_OUTSIDE_EU` and `STRIPE_PRICE_CREDITS_OUTSIDE_EU`, set together, sell the plan
and the credit packs of a buyer outside the EU through [Stripe Managed
Payments](https://docs.stripe.com/payments/managed-payments): Stripe is the seller, chooses the
payment methods, adds and pays their sales tax, sends the receipts and may refund a purchase. The
buyer says on the Billing screen whether they live in the EU; nothing checks it against the address
they give Stripe. Buyers in the EU and team plans are sold as before. To turn it on:

1. Turn Managed Payments on in the Stripe Dashboard.
2. Give the products of the plan and of the pack an eligible tax code (`txcd_10103001`, software
   as a service for business), or checkout is refused.
3. Make two more EUR prices, a monthly one on the plan's product and a one-time one on the pack's,
   each with the same amount as the one above and "tax behaviour" set to exclusive, so that tax is
   added on top. Put their ids in the two variables.

Deleting an account cancels its subscription at once, with no refund for the rest of the period.
While Stripe cannot be reached the account is deleted all the same and the cancellation is tried
again every 5 minutes. Keep `BILLING=stripe` while anyone subscribes: with it off, the
cancellation waits until it is set again.

`STRIPE_PRICE_SEAT` (a monthly price per unit, 9 € with VAT included, with the same tax code as
the plan) adds team plans: a workspace admin pays one subscription for a number of seats and
gives them to members, each of whom then has what the plan gives a person. A price below
`BILLING_PLAN_PRICE_CENTS` a seat gives nothing. A seat added is charged at once and counts once
paid; a seat removed is not refunded. The number cannot be changed from just before a period
ends until its invoice is paid, and after lowering it, the paid number is taken back (free) before
more is added. In the billing portal's settings, leave changing the plan
and its quantity off: seats are changed in Tracklet, which keeps the number above the seats
given. Each paid period brings the seats' credits to the workspace as a whole, so moving a seat
between members does not bring more. A person with their own subscription may hold a seat; their
own plan is used first and is not cancelled for them. Deleting a workspace cancels its
subscription.

The phone apps sell nothing and must not point to a way to pay (Apple and Google rules).

**Limits.** An admin sets them per workspace in Settings, **Agent actions** (or `PUT
/workspaces/{id}/ai/settings`, `limits`, by the names below), up to the maximum you set in
`.env`. A maximum you leave unset is the default, so a workspace can then only tighten it. Set
them the same for the server and the worker (the Compose files pass them to both).

| Limit | Name | Default | Your maximum |
|---|---|---|---|
| Model turns in a run | `run_turns` | 20 | `AI_MAX_RUN_TURNS` |
| Tokens in a run | `run_tokens` | 400,000 | `AI_MAX_RUN_TOKENS` |
| Model cost of a run, in credits (1 credit: a US cent) | `run_cost_cents` | 200 | `AI_MAX_RUN_COST_CENTS` |
| Minutes a run works | `run_minutes` | 15 | `AI_MAX_RUN_MINUTES` |
| Tokens of a workspace in a day | `day_tokens` | 2,000,000 | `AI_MAX_DAY_TOKENS` |
| Rows without approval in a run (or a key in an hour) | `run_rows` | 5 | `AI_MAX_RUN_ROWS` |
| Rows without approval for a person in an hour | `hour_rows` | 20 | `AI_MAX_HOUR_ROWS` |
| Rows one approved batch covers | `batch_rows` | 50 | `AI_MAX_BATCH_ROWS` |

- A run stopped by a limit says which one. Turns, tokens and money are checked before the model
  is asked, so the last turn can pass them; time is checked before every step and cuts a model
  request off.
- **Time** counts from the run's first turn. Waiting for a person's approval does not count (an
  approval can wait 7 days). Everything else does, a stopped server included.
- **Money** is what the Claude API reported, at Anthropic's list prices kept in
  `crates/server/src/ai/spend.rs`: update that table when prices change. A model it does not
  list is counted at the highest price. A request cut off by the time limit reports nothing and
  is not counted. It is a guard, not your bill.

## Monitoring
`MONITORING=1` and `GRAFANA_DOMAIN` in `.env`, then `./ctl.sh upgrade`: metrics of the host and
containers, logs, traces, Grafana dashboards and alerts by email. Everything is configured by the
files in `../monitoring`. Setting it up, the addresses and the firewall rule it needs:
[`../docs/monitoring.md`](../docs/monitoring.md).

## Error reports
Off unless you set it: with `SENTRY_DSN` in `.env` (the client key of a project of yours in
Sentry), the server and the worker report their `error!` log lines and panics there, then
`./ctl.sh upgrade`. Nothing else is sent: no requests, users, breadcrumbs, traces or log lines of
other levels, and addresses, tokens and quoted text are masked first. At most 10 reports of one
kind and 60 in all per hour per process. `SENTRY_ENVIRONMENT` names the environment (default
`production`). Releases read `tracklet-server@<version>+<commit time>`, with a `commit` tag;
`ctl.sh` builds them into the image. `./ctl.sh test-error` sends one report and prints its id.
Why and how: [ADR 0033](../docs/adr/0033-server-error-reports.md).

## Behind a tunnel (ports 80 and 443 already used)
When something else on the server owns ports 80 and 443, or you publish through a tunnel such as
Cloudflare Tunnel, set `TUNNEL_PORT=8300` (any free port) in `.env` before `./ctl.sh up`. Caddy
then listens only on `127.0.0.1:8300`, in plain HTTP, and publishes nothing. In the tunnel, add a
public hostname for `TRACKLET_DOMAIN` with the service `http://localhost:8300`, keeping the
original Host header (the default). No `A` record or certificate of your own is needed.
The server then expects two proxies appending to `X-Forwarded-For` (the tunnel's edge and Caddy);
with a different number in front, change `TRUSTED_PROXY_HOPS` in `compose.tunnel.yml`, or the
sign-in limits count the wrong address.

## Point the desktop app at it
Any one of:
- on the first screen choose **Connect to a self-hosted server** and enter
  `tracklet.example.com`; the installed app remembers it;
- for the app started from Finder, put this in
  `~/Library/Application Support/tracklet/launch.json`:
  `{ "server": "https://tracklet.example.com" }`
- from a terminal: `TRACKLET_URL=https://tracklet.example.com just desktop`.

Then **Continue with email**, type the 8-character code from the mail (or open its link, which
asks you to confirm), and create your workspace. Invite others under Settings, Members: they
install the app, point it at the same address, sign in with the invited email and open the
invitation link.

## Coding agents
In the app, Settings, Connect agents makes a key and shows what to paste or click for Claude Code,
Codex, Cursor, VS Code and others. The rest of this section is the same by hand.

Agents reach Tracklet through MCP: either the server's own endpoint, or a program run on the
machine where the agent works. On the server, make the agent (a member of every team) and a token
for it:
```sh
./ctl.sh compose run --rm --no-deps -T server --agent-token <workspace slug> "HomeControl App"
```
It prints `TRACKLET_TOKEN=` and `TRACKLET_WORKSPACE=` once. Give each bot its own name: the name
is what its comments, history and the delegate picker show, and one name is one agent (the same
name again gives another token of the same agent). An admin can rename an agent later
(`PATCH /workspaces/<id>/agents/<agent id>` with `{"name": "..."}`).

**Over HTTP** (nothing to install): the server answers MCP at `/mcp`, and at `/mcp/readonly` with
the reading tools only. Keep the token in an environment variable, not in a file you share:
- Claude Code: `claude mcp add --transport http tracklet https://tracklet.example.com/mcp
  --header "Authorization: Bearer $TRACKLET_TOKEN"` (Claude Code stores the header in its settings);
- Codex: `codex mcp add tracklet --url https://tracklet.example.com/mcp
  --bearer-token-env-var TRACKLET_TOKEN` (read from the environment each time).

A personal token that is not tied to one workspace needs `?workspace=<id>` on the address.

The tools cover issues (including estimates, due dates, parents and cycles), comments, relations,
projects, milestones, initiatives and their updates, cycles, saved views, dashboards and documents.
Rows are named by name or id. An agent is a member: team settings (cycle rules, estimate scales,
triage) stay with admins. A new tool needs the server upgraded, and the local program installed
again (`scripts/mcp_install.sh`).

**As a local program** (stdio). On your machine, from the repository:
`scripts/mcp_install.sh`, then put those two lines and `TRACKLET_URL=https://tracklet.example.com`
in `~/.tracklet/agents/claude.env` (owner-only). Register it:
- Claude Code: `claude mcp add tracklet -- ~/.tracklet/bin/tracklet-mcp-agent claude` (this
  repository's `.mcp.json` already does);
- Codex: `codex mcp add tracklet -- ~/.tracklet/bin/tracklet-mcp-agent codex`.

A token from Settings, API tokens, works too. Delegate an issue to the agent to put it on its list.

## Moving a workspace from another server
Load the other server's database into a second database next to this one, stop the server, and
look at what would be added; nothing changes without `--apply`:
```sh
./ctl.sh backup && ./ctl.sh compose stop server
SOURCE_DATABASE_URL=postgres://tracklet:<password>@postgres:5432/<database> \
  ./ctl.sh compose run --rm --no-deps -T -e SOURCE_DATABASE_URL server \
  --adopt-workspace --into <workspace slug> [--from <source slug>] [--apply]
./ctl.sh compose up -d --wait server
```
Teams, issues (with their numbers), comments, history and projects keep their ids; accounts are
matched by email; API tokens and sessions are not read. Attached files are not copied.

## Erasing a person who asks
People delete their own account in Settings, "Delete account", after a code mailed to them. Use
this for someone who writes instead. The only member of a workspace can tick it on that screen to
delete the workspace with the account (TRK-195).
Look first, then add `--apply`. Take a backup before applying; the server can stay up.
```sh
./ctl.sh backup
./ctl.sh compose run --rm --no-deps -T server --erase-account <email> [--apply]
```
Erased: the account with its sessions, API keys and registered phones, sign-in mails and
invitations to the address, the person's memberships, notifications, favorites, drafts, reminders,
settings and private views. What they wrote stays, shown as "Deleted user". The only owner of a
workspace is refused until it has another. The change log and the backups still hold what they
recorded until they are compacted or pruned.

## Privacy, support and account deletion pages
The app stores ask for public addresses. Set in `.env` an address people may write to, and the
name to be shown as running the server, then `./ctl.sh up`:

```sh
SUPPORT_EMAIL=help@<a domain of yours>
OPERATOR_NAME=<your name or your organisation's>
```

`https://<domain>/privacy`, `/terms`, `/support` and `/account-deletion` then answer; before that they say
they are not published. They state what this program keeps, sends and erases
(`crates/server/src/public_pages.rs`) and name the backup and log retention set here. Read them:
they speak for you, and anything your own setup adds (a proxy that keeps access logs, copies of
backups elsewhere) is yours to add.

People can report an issue or a comment from the apps. Reports are mailed to `SUPPORT_EMAIL`
with the reported text and kept in the `content_reports` table for 12 months; without the
address they are only kept. The app stores expect you to act on them quickly.

## Sign-in for store reviewers

Apple and Google review the phone apps with an account they can use without a mailbox. In `.env`,
set all three (off unless all are set; the server refuses to start on a half of them):

```sh
REVIEW_EMAIL=review@<a domain of yours>   # an address used for nothing else
REVIEW_CODE=<six digits, e.g. from: shuf -i 100000-999999 -n 1>
REVIEW_WORKSPACE=review-demo              # made by the next command
```

```sh
./ctl.sh up
./ctl.sh compose run --rm --no-deps -T server --review-workspace
```

The command makes that workspace with made-up issues and adds the account to it as a member. The
address is mailed nothing and signs in with the code, within the same limits on guesses as a mailed
code (20 a day). Its sessions reach that workspace only: they cannot make or join workspaces or
make keys, and the code is refused if the account is put in another one. Remove the settings and
`./ctl.sh up` to close the door: sessions made with the code end.

## Importing from Linear or GitHub Issues
Look first, then add `--apply`. Take a backup before applying; the server can stay up.
```sh
./ctl.sh backup
LINEAR_API_KEY=<personal API key> ./ctl.sh compose run --rm --no-deps -T -e LINEAR_API_KEY \
  server --import linear <workspace slug> [--apply]
GITHUB_TOKEN=<token, for private repositories> ./ctl.sh compose run --rm --no-deps -T \
  -e GITHUB_TOKEN server --import github <workspace slug> <owner/repo> --team <KEY> [--apply]
```
- Brought in: teams and statuses, labels, projects (GitHub milestones), issues with their dates,
  priority, estimate, due date, assignee, parent and archived state, and comments. Not brought in:
  cycles, documents, attached files, relations, history.
- Linear people are matched to members by email; everyone else joins as a member without an
  account, so that authors stay right. GitHub gives no addresses.
- Issues are numbered anew in their old order; each description ends with a link to where it came
  from. Running again adds only what is new and changes nothing that is already there.
- `--save <file>` keeps what was read and `--from <file>` imports it (with a mounted volume).
- Jira (Cloud or Data Center) is imported from the web app instead: Settings, Import, by an admin,
  with an API token or Jira's CSV export; people come in as above. The token is
  used for that run only and never kept.

## GitHub
Branches, pull requests and commits show on the issues they name and move them. Set it up in the
app, as an owner or admin: **Settings, GitHub, Connect GitHub**. Copy the payload URL and the
secret (shown once) into GitHub: repository or organization, **Settings, Webhooks, Add webhook**,
content type `application/json`, keep SSL verification on, and select only the events **Pull
requests** and **Pushes**. Back in the app, turn on the teams and choose where their issues go.
Tracklet only receives: it never calls GitHub and holds no GitHub credentials.

- An issue is named by its ID in a branch name or pull request title, or after a magic word in a
  description or commit message: `Fixes ENG-12` (also close, resolve, complete) completes it when
  merged; `Part of ENG-12` (also ref, related to, contributes to, toward) only links it.
- Statuses only move forward, never out of done or canceled, and only for teams turned on. An
  issue waits for every closing pull request. A pull request from a fork moves nothing until it is
  merged. Removing an ID from a pull request's text removes the link.
- On this deployment there is nothing else to do: `ctl.sh` writes `SECRET_KEY` into `.env` (`up`
  and `upgrade` add it to older files). Webhook secrets are derived from it and never stored, so a
  new key means a new secret in the app and in GitHub.

### With a server on your own computer
GitHub can only deliver to a public HTTPS address. **Do not publish the server's main port.** A
server with `DEV_AUTH` (`just server`) signs anyone in as anyone, and a tunnel
connects to it from your own machine, so the loopback-only check cannot protect you. Publish the
webhook listener instead, which serves `POST /webhooks/github/<id>` and answers 404 to everything
else:
```sh
SECRET_KEY=<output of: openssl rand -hex 32>
WEBHOOK_BIND_ADDR=127.0.0.1:8091                 # webhooks only
WEBHOOK_PUBLIC_URL=https://<your tunnel address>  # what the app shows as the payload URL
```
Put these in `.env` for `just server`. Point an HTTPS tunnel or reverse proxy that you trust at port 8091,
and at nothing else. Deliveries made while your computer or the tunnel is off are not retried by
GitHub: send them again from the webhook's **Recent Deliveries** page.

To check the listener without GitHub, sign a ping yourself (`HOOK` is the end of the payload URL):
```sh
body='{"zen":"hello"}'
sig=$(printf %s "$body" | openssl dgst -sha256 -hmac "$SECRET" | sed 's/^.* //')
curl -i "http://127.0.0.1:8091/webhooks/github/$HOOK" -H 'content-type: application/json' \
  -H 'x-github-event: ping' -H "x-hub-signature-256: sha256=$sig" -d "$body"
```

## Outgoing webhooks
The server can post events to your own service. Add one in the app, as an owner or admin:
**Settings, Webhooks, Add webhook**, then give the receiver the signing secret (shown once).

- Events: `issue`, `comment` and `project`, with `action` `create`, `update` or `remove`. Writes
  made within a few seconds of each other to one row arrive as one event, with the row as it is
  then in `data` and, for an update, the changed fields in `changed`. An issue moved to the trash
  is an update with `data.deleted` true.
  ```json
  {"id": "<delivery>", "event": "issue", "action": "update", "workspace_id": "…",
   "sync_id": 4211, "actor_id": "…", "created_at": 1795718994829,
   "changed": ["state_id"], "data": {"identifier": "ENG-12", "title": "…"}}
  ```
- Check the `Tracklet-Signature` header before trusting a request: `sha256=` followed by the
  HMAC-SHA256 of the exact body with the secret. `Tracklet-Delivery` repeats on a retry, so a
  receiver can ignore one it has handled; `sync_id` orders events.
- Answer 2xx within 10 seconds. Anything else (redirects are not followed) is tried again after
  1 minute, 5 and 30 minutes, 2 and 12 hours, then given up. Events sent in the same round wait
  for that retry; ones that happen later are tried on their own, so a retry can arrive after
  them.
- Only what the admin who added the webhook can read is sent, and nothing once they stop being an
  admin. Changes older than the log retention (`RETENTION_DAYS`) that were never queued are lost.
- Only `https://` addresses on the public internet are accepted, since this host runs other
  services. Set `WEBHOOK_ALLOW_PRIVATE=1` in `.env` to call plain HTTP or your own networks.
- Signing secrets are derived from `SECRET_KEY` and never stored.

## Link previews
Links to Figma, Loom, YouTube, Vimeo and Miro show their title, author and thumbnail. The server
asks the provider for them by oEmbed (never the link itself), from public addresses only, and keeps
the answer a day per workspace; thumbnails come through the server, so people's addresses reach no
provider. The provider learns that the link was opened on this server. Set `LINK_PREVIEWS=0` to
turn previews off.

## Issues from email
Each team can have an address: a mail to it from one of the team's members becomes an issue,
written as that person. A reply to a notification mail about one issue becomes a comment. Off
unless the three settings below are set.

1. Choose a subdomain for these addresses only, such as `in.tracklet.example`, so mail for your
   main domain is not touched. Point its MX record at a mail provider that can hand each raw mail
   to a web address: Cloudflare Email Routing with an Email Worker
   (`inbound-mail/worker.js`, an example not run yet), or another that signs the same way.
2. Set `INBOUND_DOMAIN` to that subdomain and `INBOUND_MAIL_SECRET` to a random value of at least
   32 characters, the same in the provider. The provider posts each mail to
   `/webhooks/inbound-mail` with `x-tracklet-timestamp` (Unix seconds), `x-tracklet-recipient`
   (the envelope recipient) and `x-tracklet-signature`, the hex HMAC-SHA256 of
   `{timestamp}.{recipient}.{raw mail}`.
3. Set `INBOUND_MAIL_AUTHSERV` to the name the provider's receiving server writes first in the
   `Authentication-Results` header it adds (read it in one mail received there; Cloudflare's
   documentation gives `mx.cloudflare.net`). A mail is taken only when that topmost header says
   DMARC passed naming the `From:` domain (`header.from=`), or DKIM passed for that domain
   (`header.d=`): the `From:` line alone proves nothing, and a mail with two `From:` lines is
   refused.
4. `./ctl.sh upgrade`. A workspace admin then gives a team its address with
   `POST /workspaces/{ws}/teams/{team}/inbound-address` (screens come later); a new one stops the
   old, `DELETE` removes it.
5. Before telling anyone the address, check from outside with two mails to it:
   - a genuine one from a member: it must become an issue. If it is refused as
     `not_authenticated`, the provider's verdict does not name the domain; leave the feature off.
   - one carrying a forged `Authentication-Results: <INBOUND_MAIL_AUTHSERV>; dmarc=pass
     header.from=<a member's domain>` line, sent from an address that is not that member's (a
     member's address in `From:`, from another mail account). It must be refused. If it becomes an
     issue, the provider does not put its own header first: remove the settings at once.

Nothing is ever answered to a sender: a refused mail (not a member, not vouched for, sent by a
program, too many) is only counted for the team's admins, 30 days. Neither the mail nor its sender
is kept. Attachments are not imported (the issue says how many there were).

## The browser app

Set `WEB_DIR=/home/<you>/tracklet-web` in `deploy/.env` (a directory outside the checkout), then
from your own machine:

```sh
deploy/ship_app.sh me@host -p 189     # builds apps/web and copies it
```

It is served at `https://<domain>/app/` and uses this server's `/api/web`, so upgrade the server
first when both changed. Each run keeps the files it replaces in `~/tracklet-web-rollback/<time>/`;
to go back: `cp -a ~/tracklet-web-rollback/<time>/. ~/tracklet-web/`.

### Error reports of the browser app

Off unless you set `SENTRY_WEB_DSN` in `deploy/.env` to the DSN of a Sentry project of your own
(platform React); `SENTRY_ENVIRONMENT` names the environment (`production` by default). The server
gives the DSN to the page when it starts, and the page sends its reports to this server
(`/api/web/errors`), which passes them on to that project only, at most 60 an hour from one
address. What a report holds is in `apps/web/README.md`, "Error reports".

To see the app's own code in Sentry's stack traces, ship with an organisation auth token that may
upload source maps, kept outside the checkout:

```sh
# ~/.tracklet/sentry.env (chmod 600): SENTRY_AUTH_TOKEN=… and SENTRY_ORG=<your organisation>
deploy/ship_app.sh me@host -p 189
```

`ship_app.sh` reads that file when it exists. The build then makes hidden source maps; it refuses
to run from a checkout with changes. A separate step uploads them to the `tracklet-web` project
(`SENTRY_PROJECT` names another) and deletes them, and only that step sees the token: not the
install or the build. The script refuses to ship if a map is left.

### The older WebAssembly build

The desktop app also builds for the browser (`docs/adr/0020-web-client.md`). It is no longer what
`/app/` serves, and publishing it takes the React app's place:

```sh
scripts/web_build.sh                                  # see the script for the toolchain
REPLACE_REACT_APP=1 deploy/ship_web.sh me@host -p 189
```

`deploy/ship_app.sh` puts the React app back.

## The website
A few static pages that present Tracklet (`website/`) can be served at `/`, `/agents` and
`/install`; the server's own addresses are untouched. Once, on the server:

```sh
mkdir -p ~/tracklet-site && chmod 755 ~/tracklet-site
echo "SITE_DIR=$HOME/tracklet-site" >>~/tracklet/deploy/.env
```

Then `./ctl.sh upgrade`. Copy the pages from your machine, now and after each change:
`deploy/ship_site.sh <ssh destination> [ssh options...]`. The download buttons need the Mac app
published ("The Mac app", below).

## The Mac app
The signed Mac app is downloaded from `/download/Tracklet.dmg`, and installed copies read
`/download/appcast.xml` to update themselves. Once, on the server:

```sh
mkdir -p ~/tracklet-download && chmod 755 ~/tracklet-download
echo "DOWNLOAD_DIR=$HOME/tracklet-download" >>~/tracklet/deploy/.env
```

Then `./ctl.sh upgrade`. Each release is copied there from the Mac that built it:
`scripts/mac_release.sh publish <ssh destination> [ssh options...]` (`docs/mac-release.md`).

Releases built by CI are served by GitHub instead: set `MAC_FEED_URL` and `MAC_DOWNLOAD_URL`, and
the same two addresses send people on (`docs/releases.md`, "Once, on the server").

## Push notifications

The server tells the phone apps of new notifications within seconds, straight to Apple and to
Google (no relay). Each is optional; without its key that platform gets none, and the apps do not
ask for permission. A push carries the issue's identifier and title and who did what: that text
passes through Apple's or Google's service.

- **iPhone**: in the Apple developer account, create a key with "Apple Push Notifications
  service", download the `.p8` once, and set `APNS_KEY=$(base64 < AuthKey_XXXX.p8)`,
  `APNS_KEY_ID` and `APNS_TEAM_ID` in `deploy/.env`.
- **Android**: create a Firebase project with an Android app `app.tavren.tracklet`, make a
  service account key (JSON) and set `FCM_SERVICE_ACCOUNT=$(base64 < account.json)`. The Android
  app also needs that project's own settings at build time.

Both values are secrets: they stay in `.env`. A device stops receiving when its session is signed
out, from the phone or from the list of signed-in devices.

## Backups
The `backup` service writes `deploy/backups/<UTC time>/` on its first start and then every 24
hours (`BACKUP_INTERVAL_HOURS`): a `pg_dump` with its checksum and a copy of every stored file
(unchanged files are hard links). Backups older than 14 days are deleted, but never the newest 3
(`BACKUP_KEEP_DAYS`, `BACKUP_KEEP_MIN`). `./ctl.sh status` shows the service unhealthy when
backups stop succeeding.

**Copy them off the server** (and the `.env` file): a backup on the same disk does not survive
losing the disk. From another machine, daily:
```sh
deploy/pull_backups.sh you@server:tracklet/deploy ~/tracklet-backups
```
It copies every backup and `.env` (as `env`, readable by you alone: it holds the server's
secrets), never deletes what it has, and fails unless the newest backup matches its checksum and
is less than 48 hours old. The files belong to root: sign in as an account that may read them, or
set `RSYNC_REMOTE="sudo -n rsync"`; other ssh options go in `RSYNC_RSH="ssh -p 189"`. To run it
every day at noon, add to `crontab -e` (with a key that needs no passphrase, or one your agent
holds):
```
0 12 * * * /path/to/tracklet/deploy/pull_backups.sh you@server:tracklet/deploy $HOME/tracklet-backups
```
Rehearse a restore from that copy once (see "On a new server" below, on your own machine).

### A copy off the server, encrypted
The server can send each backup itself to an S3 compatible bucket somewhere else. It is off until
`OFFSITE_S3_ENDPOINT` is set in `.env`. Each copy is one file, `backups/<UTC time>.tar.age`:
encrypted with [age](https://age-encryption.org) to your public key before it leaves, so neither
the server nor the provider can read it.

**Once.** On your own machine, never on the server, with age 1.3 or later (`age --version`):
```sh
age-keygen -pq -o tracklet-backup.key     # prints the public key, age1pq1...
```
`-pq` makes a post-quantum key, so that a copy taken today stays unreadable to a future quantum
computer. Its public key is long (about 2,000 characters): put it in `.env` whole, on one line.
An older `age1...` key still works, without that protection.
**Keep `tracklet-backup.key` safe, in two places** (a password manager and, say, a USB stick).
Without it the off-site copies cannot be read by anyone, and nothing can replace it.

At the provider, make a private bucket with versioning (and object lock, if offered) and an access
key that may read and write objects but **not delete** them: a broken or taken-over server then
cannot remove the copies it made. Then set the `OFFSITE_` lines of `.env` (see `env.example`) and
run `./ctl.sh up`, then `./ctl.sh backup`, which must end with `off-site copy of ... sent`.

**What a copy holds:** the database (and Temporal's), every stored file, and `.env`. It does not
hold `secrets/vault.keys`, and does not need to: backups never contain the tokens that key opens
("The token vault"), so on a new server you make a new key and connect GitLab, Slack and Sentry
again. Certificates are issued anew; the web app, website and Mac downloads are shipped again from
this repository.

**When it fails**, `./ctl.sh logs backup` says `OFF-SITE UPLOAD FAILED`, it is tried again every
5 minutes, and `./ctl.sh status` shows `backup` unhealthy once no copy is recent. An upgrade still
succeeds. Nothing mails you about it: look at the status now and then.

**Old copies** are removed by the bucket, not the server. Set a lifecycle rule on it (at
Scaleway: the bucket's **Lifecycle rules** tab): expire objects 30 days after they are made,
delete noncurrent versions 1 day after that, and abort incomplete multipart uploads after 1 day
(the server may not abort them itself). The second part is the one that frees the space: in a
versioned bucket, expiring only hides an object. A rule like this also removes
the last copies when the server stops sending them, so notice that within the 30 days. Each copy
holds everything, so the bucket holds about 30 times one backup. If you change the number, say so
to the people who read your privacy page.

**Restore from it**, for a lost server or one older than the local backups. On your own machine,
download the file from the provider's console, or with an S3 client (`aws configure --profile
backups` asks for the key, so it stays off the command line):
```sh
aws --profile backups --endpoint-url https://s3.fr-par.scw.cloud s3 ls s3://<bucket>/backups/
aws --profile backups --endpoint-url https://s3.fr-par.scw.cloud s3 cp s3://<bucket>/backups/<name>.tar.age .
mkdir -m 700 restore
age -d -i tracklet-backup.key <name>.tar.age | tar -xf - -C restore     # restore/<name>/ and restore/env
```
On a new server, install Docker and this repository as above. Instead of `init`, copy
`restore/env` to `deploy/.env` and `restore/<name>` into `deploy/backups/`, make a new
`secrets/vault.keys` if you use connectors, and run `./ctl.sh up && ./ctl.sh restore <name>`.
Point the domain at the new server. Then delete `restore/` from your machine: it is the whole
server in the clear. Try this once before you need it; `python3 -I deploy/test/drill.py
--offsite` rehearses it with a stand-in bucket.

```sh
./ctl.sh backup                       # one now
./ctl.sh backups                      # what there is
./ctl.sh restore 20260101T030000Z     # replace all data (asks; takes a safety backup first)
```
After a restore every app reloads its workspace from the server. Changes made after that backup
are gone, and people who signed in after it sign in again.

**On a new server**: install as above, but copy your saved `.env` into `deploy/` instead of
running `init`, copy the backup directory into `deploy/backups/`, then
`./ctl.sh up && ./ctl.sh restore <name>`.

## Without a git remote
When the server cannot fetch this repository, send it the committed code from your machine:
```sh
deploy/ship.sh you@server            # extra ssh options go after the destination
ssh you@server 'cd tracklet/deploy && ./ctl.sh upgrade'
```
The first time, run `./ctl.sh init`, edit `.env` and `./ctl.sh up` there instead of `upgrade`.

## Upgrade
```sh
git pull
cd deploy && ./ctl.sh upgrade
```
It builds the new image (a failed build changes nothing), takes a backup, restarts, waits for
the health checks and prints the command to go back. Database migrations run on start and are
not reversible, so going back means restoring that backup with the old version:
`./ctl.sh restore <backup> --version <old version>` (earlier images stay on the server; free
space now and then with `docker image prune`). Upgrade the desktop apps when you upgrade the
server.

Postgres, Caddy, NATS and the object store are pinned by digest in `compose.yml`; they change
only when that file does. A new Postgres major version needs a dump and restore, which is what
`restore` does: back up, change the image, remove the `pgdata` volume, `up`, `restore`.

## Operating
`./ctl.sh status`, `./ctl.sh logs server`, `./ctl.sh down` (data stays in Docker volumes; never
add `--volumes` unless you mean to delete everything). The server limits sign-in requests per
email and per client address, refuses to start with the development login on a network address,
and does not expose `/metrics`.

| Symptom | Look at |
|---|---|
| No certificate | DNS record and ports 80/443; `./ctl.sh logs caddy` |
| No sign-in mail | `./ctl.sh test-email`, `./ctl.sh logs server`, spam folder, `SIGNUP_ALLOWED` |
| `server` unhealthy | `./ctl.sh logs server` (settings are checked at start and explained) |

## Rehearse it on your own machine
`python3 -I deploy/test/drill.py` runs this deployment under its own compose project on
localhost ports 28443, 28480 and 28025 with a private certificate and a mail catcher that
requires STARTTLS and a password: HTTPS and exposure checks, email sign-in, upload, backup,
destruction of the data, restore, retention, upgrade, then removal of everything it created.
With `--offsite`, a stand-in bucket as well: a failing upload shows, the copy is encrypted, and the
restore starts from the copy alone, with the local backups gone.
