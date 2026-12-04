#!/usr/bin/env bash
# Gives the release workflow what it signs with (docs/releases.md). Run by the owner of the keys,
# on the Mac that holds them. It creates the `release` environment, which asks for the owner's
# approval and opens only to `v*` tags, then stores each secret in it. Values go from the
# keychain or a file to GitHub: none is printed or written into the repository, and what has to
# be a file on the way is removed when the script ends.
#
#   scripts/ci_secrets.sh first                   all a first release needs: the three below
#   scripts/ci_secrets.sh environment             the environment and its protection
#   scripts/ci_secrets.sh mac [certificate.p12]   Developer ID, notary and update keys; the
#                                                 certificate comes from the login keychain
#                                                 unless a file is given
#   scripts/ci_secrets.sh android                 the upload key (and google-services.json)
#   scripts/ci_secrets.sh ios <AuthKey_ID.p8>     the App Store Connect key, and turns iOS on
#   scripts/ci_secrets.sh sentry                  the Sentry organisation token and the apps' DSNs
#   scripts/ci_secrets.sh play <account.json>     the Play service account, and turns on uploads
#                                                 to internal testing
set -euo pipefail
cd "$(dirname "$0")/.."

die() { echo "ci_secrets: $*" >&2; exit 1; }
usage() { sed -n '2,17p' "$0" >&2; exit 2; }
command -v gh >/dev/null || die "install the GitHub command line (gh) and sign in"
repo=$(gh repo view --json nameWithOwner --jq .nameWithOwner)

settings=${TRACKLET_RELEASE_ENV:-$HOME/.tracklet/release.env}
# shellcheck source=/dev/null
[ ! -f "$settings" ] || . "$settings"

# Keys pass through here: readable by their owner only, and removed whatever happens.
umask 077
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# The secret's value is read from standard input.
secret() { gh secret set "$1" --repo "$repo" --env release; }
ask() { local answer; read -r -p "$1: " answer; [ -n "$answer" ] || die "nothing given"; printf %s "$answer"; }

environment() {
  local me
  me=$(gh api user --jq .id)
  gh api --method PUT "repos/$repo/environments/release" --input - >/dev/null <<JSON
{"reviewers":[{"type":"User","id":$me}],
 "deployment_branch_policy":{"protected_branches":false,"custom_branch_policies":true}}
JSON
  gh api "repos/$repo/environments/release/deployment-branch-policies" \
    --jq '.branch_policies[].name' | grep -qxF 'v*' ||
    gh api --method POST "repos/$repo/environments/release/deployment-branch-policies" \
      -f name='v*' -f type=tag >/dev/null
  echo "environment 'release' of $repo: your approval, v* tags only"
}

# Secrets are stored only in an environment that is protected.
protected() {
  gh api "repos/$repo/environments/release" --jq '[.protection_rules[].type] | join(" ")' 2>/dev/null |
    grep -q required_reviewers || die "run '$0 environment' first"
}

# Writes to $1 a .p12 holding the signing certificate and its key, opened by $PICKED_PASSWORD.
# The keychain can only hand over all its identities at once: the one wanted is picked out here,
# and the rest is removed before anything is sent.
export_certificate() {
  local keychain=${TRACKLET_KEYCHAIN:-$HOME/Library/Keychains/login.keychain-db}
  echo "exporting '$TRACKLET_SIGN_IDENTITY': macOS asks before it lets each key go"
  ALL_PASSWORD=$(openssl rand -hex 24)
  export ALL_PASSWORD
  security export -k "$keychain" -t identities -f pkcs12 -P "$ALL_PASSWORD" -o "$work/all.p12" >/dev/null ||
    die "the keychain did not export; you can export the .p12 yourself and give it to '$0 mac'"
  /usr/bin/openssl pkcs12 -in "$work/all.p12" -passin env:ALL_PASSWORD -nodes 2>/dev/null |
    python3 -I scripts/pick_identity.py "$TRACKLET_SIGN_IDENTITY" >"$work/one.pem" ||
    die "could not pick the certificate out of the export"
  /usr/bin/openssl pkcs12 -export -in "$work/one.pem" -inkey "$work/one.pem" \
    -name "$TRACKLET_SIGN_IDENTITY" -passout env:PICKED_PASSWORD -out "$1"
  rm -f "$work/all.p12" "$work/one.pem"
  unset ALL_PASSWORD
}

mac() {
  local certificate=${1:-} password
  : "${TRACKLET_SIGN_IDENTITY:?see docs/mac-release.md}"
  protected
  if [ -z "$certificate" ]; then
    certificate=$work/developer-id.p12
    PICKED_PASSWORD=$(openssl rand -hex 24)
    export PICKED_PASSWORD
    export_certificate "$certificate"
    password=$PICKED_PASSWORD
    unset PICKED_PASSWORD
  else
    [ -f "$certificate" ] || die "no file $certificate"
    read -r -s -p "Password of that .p12: " password
    echo
  fi
  base64 <"$certificate" | secret MACOS_CERT_P12
  printf %s "$password" | secret MACOS_CERT_PASSWORD
  printf %s "$TRACKLET_SIGN_IDENTITY" | secret MACOS_SIGN_IDENTITY

  # The notary key made for this Mac, when there is just the one.
  local keys=("$HOME"/.tracklet/AuthKey_*.p8) notary
  if [ ${#keys[@]} -eq 1 ] && [ -f "${keys[0]}" ]; then
    notary=${keys[0]}
    echo "notary key: $notary"
  else
    notary=$(ask "Notary key file (the AuthKey_ID.p8)")
    notary=${notary/#\~/$HOME}
  fi
  [ -f "$notary" ] || die "no file $notary"
  base64 <"$notary" | secret NOTARY_KEY_P8
  local id=${notary##*AuthKey_}
  printf %s "${id%.p8}" | secret NOTARY_KEY_ID
  ask "Issuer id (App Store Connect, Users and Access, Integrations)" | secret NOTARY_ISSUER_ID

  scripts/fetch_sparkle.sh
  # The keychain asks before it gives the key away.
  packaging/macos/vendor/sparkle-bin/generate_keys --account tracklet -x "$work/update.key"
  secret SPARKLE_PRIVATE_KEY <"$work/update.key"
  echo "Mac: done."
}

android() {
  protected
  local keystore=${TRACKLET_KEYSTORE:-$HOME/.tracklet/upload.jks}
  [ -f "$keystore" ] || die "no upload key at $keystore"
  base64 <"$keystore" | secret ANDROID_KEYSTORE
  security find-generic-password -s tracklet-android-upload -a upload -w | tr -d '\n' |
    secret ANDROID_KEYSTORE_PASSWORD
  local push=apps/mobile/androidApp/google-services.json
  if [ -f "$push" ]; then
    secret ANDROID_GOOGLE_SERVICES <"$push"
  else
    echo "no $push: releases are built without push notifications"
  fi
  echo "Android: done"
}

# Typed without echo; an empty answer leaves what is stored as it is.
ask_hidden() { local answer; read -r -s -p "$1: " answer; echo >&2; printf %s "$answer"; }

# docs/sentry.md: the organisation token records releases (and, later, uploads debug files and
# source maps); each app's DSN is built into the official apps only.
sentry() {
  protected
  local token dsn surface
  token=$(ask_hidden "Sentry organisation token (Settings, Developer Settings, Organization Tokens; empty: keep)")
  if [ -n "$token" ]; then
    printf %s "$token" | secret SENTRY_AUTH_TOKEN
  fi
  for surface in desktop ios android; do
    dsn=$(ask_hidden "DSN of tracklet-$surface (Project Settings, Client Keys; empty: keep)")
    if [ -n "$dsn" ]; then
      case $dsn in https://*@*) ;; *) die "that is not a DSN (https://<key>@<host>/<project>)" ;; esac
      printf %s "$dsn" | secret "SENTRY_DSN_$(printf %s "$surface" | tr '[:lower:]' '[:upper:]')"
    fi
  done
  echo "Sentry: done"
}

ios() {
  local key=${1:?"the AuthKey_ID.p8 of an App Store Connect key that may sign and upload"}
  [ -f "$key" ] || die "no file $key"
  protected
  base64 <"$key" | secret APPSTORE_KEY_P8
  local id=${key##*AuthKey_}
  printf %s "${id%.p8}" | secret APPSTORE_KEY_ID
  ask "Issuer id" | secret APPSTORE_ISSUER_ID
  gh variable set RELEASE_IOS --repo "$repo" --body true
  echo "iOS: done"
}

play() {
  local account=${1:?"the JSON key of a Google Cloud service account invited to the Play Console"}
  [ -f "$account" ] || die "no file $account"
  python3 -I -c 'import json, sys; assert json.load(open(sys.argv[1]))["type"] == "service_account"' \
    "$account" 2>/dev/null || die "$account is not a service account's JSON key"
  protected
  secret PLAY_SERVICE_ACCOUNT_JSON <"$account"
  gh variable set RELEASE_PLAY --repo "$repo" --body true
  echo "Play: done. While the app has never been published, also run:"
  echo "  gh variable set PLAY_RELEASE_STATUS --repo $repo --body draft"
}

case ${1:-} in
  first)
    environment
    mac
    android
    ;;
  environment) environment ;;
  mac) shift; mac "$@" ;;
  android) android ;;
  ios) shift; ios "$@" ;;
  sentry) sentry ;;
  play) shift; play "$@" ;;
  *) usage ;;
esac
