#!/usr/bin/env bash
# Gives the release workflow what it signs with (docs/releases.md). Run by the owner of the keys,
# on the Mac that holds them. It creates the `release` environment, which asks for the owner's
# approval and opens only to `v*` tags, then stores each secret in it. Values go from the
# keychain or a file straight to GitHub: none is printed or written into the repository.
#
#   scripts/ci_secrets.sh first <certificate.p12>  all a first release needs: the three below
#   scripts/ci_secrets.sh environment              the environment and its protection
#   scripts/ci_secrets.sh mac <certificate.p12>    Developer ID, notary and update keys
#   scripts/ci_secrets.sh android                  the upload key (and google-services.json)
#   scripts/ci_secrets.sh ios <AuthKey_ID.p8>      the App Store Connect key, and turns iOS on
set -euo pipefail
cd "$(dirname "$0")/.."

die() { echo "ci_secrets: $*" >&2; exit 1; }
usage() { sed -n '2,12p' "$0" >&2; exit 2; }
command -v gh >/dev/null || die "install the GitHub command line (gh) and sign in"
repo=$(gh repo view --json nameWithOwner --jq .nameWithOwner)

settings=${TRACKLET_RELEASE_ENV:-$HOME/.tracklet/release.env}
# shellcheck source=/dev/null
[ ! -f "$settings" ] || . "$settings"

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

mac() {
  local certificate=${1:?"the .p12 of the Developer ID Application certificate"}
  [ -f "$certificate" ] || die "no file $certificate"
  : "${TRACKLET_SIGN_IDENTITY:?see docs/mac-release.md}"
  protected
  base64 <"$certificate" | secret MACOS_CERT_P12
  local password
  read -r -s -p "Password of that .p12: " password
  echo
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
  echo "Mac: done. Delete $certificate if it was made for this."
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

case ${1:-} in
  first)
    [ -f "${2:-}" ] || die "give the .p12 of the Developer ID Application certificate"
    environment
    mac "$2"
    android
    ;;
  environment) environment ;;
  mac) shift; mac "$@" ;;
  android) android ;;
  ios) shift; ios "$@" ;;
  *) usage ;;
esac
