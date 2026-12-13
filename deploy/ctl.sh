#!/usr/bin/env bash
# Operate a Tracklet deployment. Run on the server, from anywhere:
#   ctl.sh init <domain> <acme email>   write deploy/.env with fresh secrets
#   ctl.sh up                           build this checkout and start (or update) everything
#   ctl.sh upgrade                      back up, then `up`; prints how to go back
#   ctl.sh apply                        apply changed settings in .env, without building
#   ctl.sh status | logs [service]
#   ctl.sh test-email <address>         check the SMTP settings
#   ctl.sh test-error                   send one error report (check SENTRY_DSN)
#   ctl.sh backup | backups
#   ctl.sh restore <backup> [--version <v>] [--yes]
#   ctl.sh down                         stop (data stays)
#   ctl.sh compose <args...>            plain docker compose with this deployment's files
# TUNNEL_PORT in .env: no public ports, a tunnel on this host forwards to it (compose.tunnel.yml).
# WEB_DIR in .env: Caddy serves the browser app found there under /app/ (compose.web.yml).
# DOWNLOAD_DIR in .env: the Mac app and its updates, under /download/ (compose.download.yml).
# SITE_DIR in .env: the public website at / (compose.site.yml).
# TEMPORAL=1 in .env: Temporal and the worker, for integrations and agents (compose.temporal.yml).
# MONITORING=1 in .env: metrics, logs, traces, Grafana and alerts (compose.monitoring.yml; needs
# TEMPORAL=1 and GRAFANA_DOMAIN; see ../docs/monitoring.md).
# OFFSITE_S3_ENDPOINT in .env: the backups are also sent, encrypted, elsewhere (compose.offsite.yml).
# TRACKLET_ENV_FILE, TRACKLET_PROJECT and TRACKLET_COMPOSE_EXTRA override the settings file,
# the compose project name and add compose files, separated by ":" (used by test/drill.py).
set -euo pipefail
dir=$(cd "$(dirname "$0")" && pwd)
env_file=${TRACKLET_ENV_FILE:-$dir/.env}

die() { echo "ctl: $*" >&2; exit 1; }

compose() {
  [ -f "$env_file" ] || die "$env_file is missing: run ctl.sh init <domain> <email>"
  local files=(-f "$dir/compose.yml")
  [ -z "$(setting TUNNEL_PORT)" ] || files+=(-f "$dir/compose.tunnel.yml")
  [ -z "$(setting WEB_DIR)" ] || files+=(-f "$dir/compose.web.yml")
  [ -z "$(setting DOWNLOAD_DIR)" ] || files+=(-f "$dir/compose.download.yml")
  [ -z "$(setting SITE_DIR)" ] || files+=(-f "$dir/compose.site.yml")
  [ "$(setting TEMPORAL)" != 1 ] || files+=(-f "$dir/compose.temporal.yml")
  # Before the monitoring: Compose 5.1 refuses a file merged after its empty `security_opt`.
  if offsite; then
    files+=(-f "$dir/compose.offsite.yml")
    local -x OFFSITE_ENV_FILE=$env_file
  fi
  if monitoring; then
    files+=(-f "$dir/compose.monitoring.yml")
    # Behind a tunnel the certificate is not Caddy's, as for Tracklet's own address.
    local site
    site=$(setting GRAFANA_DOMAIN)
    [ -z "$(setting TUNNEL_PORT)" ] || site="http://$site"
    local -x GRAFANA_SITE=$site
    local -x MONITORING_CONFIG_HASH
    MONITORING_CONFIG_HASH=$(config_hash)
  fi
  local extra
  if [ -n "${TRACKLET_COMPOSE_EXTRA:-}" ]; then
    IFS=: read -r -a extra <<<"$TRACKLET_COMPOSE_EXTRA"
    local file
    for file in "${extra[@]}"; do files+=(-f "$file"); done
  fi
  local project=()
  [ -z "${TRACKLET_PROJECT:-}" ] || project=(-p "$TRACKLET_PROJECT")
  docker compose --project-directory "$dir" ${project[@]+"${project[@]}"} \
    --env-file "$env_file" "${files[@]}" "$@"
}

setting() { sed -n "s/^$1=//p" "$env_file" | tail -n 1; }

monitoring() { [ "$(setting MONITORING)" = 1 ]; }

offsite() { [ -n "$(setting OFFSITE_S3_ENDPOINT)" ]; }

# With an off-site copy: say what is missing before anything is built or stopped.
ensure_offsite() {
  offsite || return 0
  local key
  for key in OFFSITE_S3_BUCKET OFFSITE_S3_REGION OFFSITE_S3_ACCESS_KEY OFFSITE_S3_SECRET_KEY \
    OFFSITE_AGE_RECIPIENT; do
    [ -n "$(setting $key)" ] || die "OFFSITE_S3_ENDPOINT needs $key in $env_file"
  done
  case $(setting OFFSITE_AGE_RECIPIENT | tr -d "\"'") in
    age1*) ;;
    *) die "OFFSITE_AGE_RECIPIENT must be an age public key (age1...), never the private key" ;;
  esac
}

# A sum of every configuration file the monitoring services and Caddy read from this checkout.
config_hash() {
  (cd "$dir/.." && find monitoring deploy/Caddyfile deploy/Caddyfile.tunnel deploy/routes.caddy \
    -type f -print0 | LC_ALL=C sort -z | xargs -0 cat | cksum | tr ' ' -)
}

set_setting() {
  local tmp
  tmp=$(mktemp "$env_file.XXXXXX")
  grep -v "^$1=" "$env_file" >"$tmp" || true
  echo "$1=$2" >>"$tmp"
  chmod 600 "$tmp"
  mv "$tmp" "$env_file"
}

secret() { od -An -N24 -tx1 /dev/urandom | tr -d ' \n'; }

# Settings files written before the GitHub integration have no SECRET_KEY: make one.
ensure_secret_key() {
  [ -n "$(setting SECRET_KEY)" ] || set_setting SECRET_KEY "$(secret)"
}

# The Temporal version this checkout runs, as pinned in compose.temporal.yml.
temporal_pinned() {
  sed -n 's|.*image: temporalio/server:\([0-9.]*\).*|\1|p' "$dir/compose.temporal.yml" | head -n 1
}

# With TEMPORAL=1: make its database password once, and refuse to jump over a minor version
# (its schema is updated one minor version at a time).
ensure_temporal() {
  [ "$(setting TEMPORAL)" = 1 ] || return 0
  [ -n "$(setting TEMPORAL_DB_PASSWORD)" ] || set_setting TEMPORAL_DB_PASSWORD "$(secret)"
  local running pinned
  running=$(setting TEMPORAL_VERSION)
  pinned=$(temporal_pinned)
  [ -n "$running" ] || return 0
  [ "${running%%.*}" = "${pinned%%.*}" ] || die "Temporal $running to $pinned changes the major version: upgrade by hand"
  local from to
  from=$(echo "$running" | cut -d. -f2)
  to=$(echo "$pinned" | cut -d. -f2)
  [ $((to - from)) -le 1 ] || die "Temporal $running to $pinned skips a minor version: deploy 1.$((from + 1)) first"
  [ $((to - from)) -ge 0 ] || die "Temporal $pinned is older than the $running that ran: its schema cannot go back a minor version"
}

# With MONITORING=1: check what it needs and make, once, what can be made.
ensure_monitoring() {
  monitoring || return 0
  [ "$(setting TEMPORAL)" = 1 ] || die "MONITORING=1 needs TEMPORAL=1"
  [ -n "$(setting GRAFANA_DOMAIN)" ] || die "MONITORING=1 needs GRAFANA_DOMAIN in $env_file"
  local key
  for key in GRAFANA_ADMIN_PASSWORD MONITORING_DB_PASSWORD; do
    [ -n "$(setting $key)" ] || set_setting $key "$(secret)"
  done
  [ -n "$(setting ALERT_EMAIL)" ] || set_setting ALERT_EMAIL "$(setting ACME_EMAIL)"
  # Grafana wants the bare address of `SMTP_FROM='Name <address>'`.
  [ -n "$(setting GRAFANA_SMTP_FROM)" ] ||
    set_setting GRAFANA_SMTP_FROM "$(setting SMTP_FROM | sed -e "s/^['\"]//" -e "s/['\"]$//" -e 's/.*<\(.*\)>.*/\1/')"
  # The group that may open the Docker socket (Linux; Docker Desktop uses 0).
  [ -n "$(setting DOCKER_GID)" ] ||
    set_setting DOCKER_GID "$(stat -c %g /var/run/docker.sock 2>/dev/null || echo 0)"
}

# The version of the checkout: the image tag, so earlier builds stay available. A copy made
# without git (ship.sh) names it in deploy/VERSION.
checkout_version() {
  local v
  if [ -f "$dir/VERSION" ]; then
    cat "$dir/VERSION"
    return
  fi
  v=$(git -C "$dir" rev-parse --short=12 HEAD 2>/dev/null) || v=$(date -u +%Y%m%d%H%M%S)
  if [ -n "$(git -C "$dir" status --porcelain --untracked-files=no 2>/dev/null)" ]; then
    v="$v-modified"
  fi
  echo "$v"
}

# The time of the checkout's commit, which Sentry releases are numbered by (docs/sentry.md): a
# copy made by ship.sh names it in deploy/BUILD. Empty when neither says.
checkout_build() {
  if [ -f "$dir/BUILD" ]; then
    cat "$dir/BUILD"
    return
  fi
  git -C "$dir" log -1 --format=%ct 2>/dev/null || true
}

# The services that are Tracklet itself: those that exist without monitoring. (Services of extra
# files are left out of this list; `up` starts them when one of these depends on them.)
core_services() {
  (
    monitoring() { false; }
    TRACKLET_COMPOSE_EXTRA="" compose config --services
  )
}

# The services `up` waits for. With an off-site copy the backups' health also says whether the
# upload works, which must not make an upgrade look failed.
waited() { if offsite; then grep -vx backup; else cat; fi; }

# Arguments are passed to `compose up`.
start() {
  if monitoring; then
    # Tracklet first and on its own: trouble in monitoring must not look like a failed
    # upgrade, whose answer is restoring a backup.
    local core
    core=$(core_services | waited) || return 1
    # shellcheck disable=SC2086
    compose up -d --wait --wait-timeout 300 "$@" $core || return 1
  elif offsite; then
    local rest
    rest=$(compose config --services | waited) || return 1
    # shellcheck disable=SC2086
    compose up -d --wait --wait-timeout 300 --remove-orphans "$@" $rest || return 1
  else
    compose up -d --wait --wait-timeout 300 --remove-orphans "$@" || return 1
  fi
  [ "$(setting TEMPORAL)" != 1 ] || set_setting TEMPORAL_VERSION "$(temporal_pinned)"
  echo "running version $(setting TRACKLET_VERSION)"
  if monitoring; then
    local all
    all=$(compose config --services | waited) || return 1
    # shellcheck disable=SC2086
    compose up -d --wait --wait-timeout 300 --remove-orphans "$@" $all ||
      echo "ctl: warning: Tracklet runs, but monitoring did not become healthy: ctl.sh status" >&2
  fi
  # Anew each time: the settings file is replaced, not rewritten, and the container holds one.
  if offsite; then
    compose up -d --no-deps --force-recreate "$@" backup || return 1
  fi
}

take_backup() { compose run --rm --no-deps -T backup tracklet-backup; }

cmd=${1:-}
[ $# -eq 0 ] || shift
case "$cmd" in
  init)
    [ $# -eq 2 ] || die "usage: ctl.sh init <domain> <acme email>"
    [ ! -e "$env_file" ] || die "$env_file exists; edit it instead"
    (umask 077 && cp "$dir/env.example" "$env_file")
    set_setting TRACKLET_DOMAIN "$1"
    set_setting ACME_EMAIL "$2"
    set_setting SIGNUP_ALLOWED "$2"
    set_setting POSTGRES_PASSWORD "$(secret)"
    set_setting S3_ACCESS_KEY "$(secret | cut -c1-20)"
    set_setting S3_SECRET_KEY "$(secret)"
    set_setting SECRET_KEY "$(secret)"
    echo "wrote $env_file: now fill in the SMTP_ lines, keep a copy somewhere safe, then ctl.sh up"
    ;;
  up)
    ensure_secret_key
    ensure_temporal
    ensure_monitoring
    ensure_offsite
    set_setting TRACKLET_VERSION "$(checkout_version)"
    TRACKLET_BUILD=$(checkout_build) compose build server storage-init
    start
    ;;
  apply)
    version=$(setting TRACKLET_VERSION)
    [ -n "$version" ] || die "nothing is running yet: ctl.sh up"
    image=$(setting TRACKLET_IMAGE)
    docker image inspect "${image:-tracklet-server}:$version" >/dev/null 2>&1 ||
      die "no image of version $version here: ctl.sh up"
    ensure_secret_key
    ensure_temporal
    ensure_monitoring
    ensure_offsite
    start --no-build
    ;;
  upgrade)
    old=$(setting TRACKLET_VERSION)
    new=$(checkout_version)
    ensure_temporal
    ensure_monitoring
    ensure_offsite
    # Build first: a failing build changes nothing.
    TRACKLET_VERSION=$new TRACKLET_BUILD=$(checkout_build) compose build server storage-init
    saved=$(take_backup | tail -n 1)
    echo "backup before the upgrade: $saved"
    set_setting TRACKLET_VERSION "$new"
    ensure_secret_key
    back="ctl.sh restore $saved --version ${old:-<previous>}"
    start || die "the new version did not become healthy. Go back with: $back"
    echo "to go back: $back"
    ;;
  status) compose ps ;;
  logs) compose logs --tail=200 -f "$@" ;;
  test-email)
    [ $# -eq 1 ] || die "usage: ctl.sh test-email <address>"
    compose run --rm --no-deps -T server --send-test-email "$1"
    ;;
  test-error) compose run --rm --no-deps -T server --send-test-error ;;
  backup)
    take_backup
    if offsite; then
      compose run --rm --no-deps -T backup tracklet-offsite upload ||
        die "the backup is here, but its off-site copy failed"
    fi
    ;;
  backups)
    compose run --rm --no-deps -T backup bash -c \
      'for m in /backups/[0-9]*/manifest.txt; do if [ -f "$m" ]; then paste -sd " " "$m"; fi; done'
    ;;
  restore)
    name=${1:-}
    [ -n "$name" ] || die "usage: ctl.sh restore <backup> [--version <v>] [--yes]"
    shift
    version="" yes=""
    while [ $# -gt 0 ]; do
      case "$1" in
        --version) version=${2:?--version needs a value}; shift 2 ;;
        --yes) yes=1; shift ;;
        *) die "unknown option $1" ;;
      esac
    done
    compose run --rm --no-deps -T backup test -f "/backups/$name/manifest.txt" ||
      die "no complete backup $name (see ctl.sh backups)"
    if [ -n "$version" ]; then
      image=$(setting TRACKLET_IMAGE)
      # Never build the current code under an old version's name.
      docker image inspect "${image:-tracklet-server}:$version" >/dev/null 2>&1 ||
        die "no image of version $version here: check that commit out, run ctl.sh up, then restore"
    fi
    if [ -z "$yes" ]; then
      read -r -p "Replace all current data with backup $name? Type yes: " answer
      [ "$answer" = yes ] || die "nothing changed"
    fi
    compose stop server backup
    [ "$(setting TEMPORAL)" != 1 ] || compose stop worker temporal
    # Without retention: it must not delete the (possibly old) backup about to be restored.
    if safety=$(export BACKUP_KEEP_DAYS=36500 && take_backup); then
      echo "safety backup of the current data: $(echo "$safety" | tail -n 1)"
    else
      echo "ctl: warning: the current data could not be backed up" >&2
      if [ -z "$yes" ]; then
        read -r -p "Restore anyway? Type yes: " answer
        [ "$answer" = yes ] || { start; die "nothing changed"; }
      fi
    fi
    compose run --rm --no-deps -T backup tracklet-restore "$name"
    [ -z "$version" ] || set_setting TRACKLET_VERSION "$version"
    start
    # The restored database is the truth: running syncs start again from it.
    [ "$(setting TEMPORAL)" != 1 ] ||
      compose run --rm --no-deps -T server --restart-syncs ||
      echo "ctl: warning: syncs were not restarted: ctl.sh compose run --rm --no-deps -T server --restart-syncs" >&2
    ;;
  down) compose down ;;
  compose) compose "$@" ;;
  *) sed -n '2,17p' "$0" >&2; exit 1 ;;
esac
