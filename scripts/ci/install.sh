#!/usr/bin/env bash
# Install one pinned CI tool from its release archive, refusing a download whose checksum differs.
# Linux x86-64 only (the CI runners).
# Usage: scripts/ci/install.sh gitleaks|actionlint|cargo-deny|cargo-nextest|mold
set -euo pipefail
case ${1:-} in
  gitleaks)
    url=https://github.com/gitleaks/gitleaks/releases/download/v8.30.1/gitleaks_8.30.1_linux_x64.tar.gz
    sum=551f6fc83ea457d62a0d98237cbad105af8d557003051f41f3e7ca7b3f2470eb strip=0 member=gitleaks ;;
  actionlint)
    url=https://github.com/rhysd/actionlint/releases/download/v1.7.12/actionlint_1.7.12_linux_amd64.tar.gz
    sum=8aca8db96f1b94770f1b0d72b6dddcb1ebb8123cb3712530b08cc387b349a3d8 strip=0 member=actionlint ;;
  cargo-deny)
    v=0.22.2 name=cargo-deny-0.22.2-x86_64-unknown-linux-musl
    url=https://github.com/EmbarkStudios/cargo-deny/releases/download/$v/$name.tar.gz
    sum=9f831cfb5d03a5093c0810091a7bd3b5e4724a1288cbe5718d8ce8cef2590adf strip=1 member=$name/cargo-deny ;;
  cargo-nextest)
    # Its releases publish no checksum: this one is the sha256 of the archive as downloaded.
    url=https://github.com/nextest-rs/nextest/releases/download/cargo-nextest-0.9.152/cargo-nextest-0.9.152-x86_64-unknown-linux-gnu.tar.gz
    sum=d039b43c3e0958441b6ad0a39c8884d018b3d2e8fb9928f209074b1100b5e17a strip=0 member=cargo-nextest ;;
  mold)
    # A faster linker, made the system's `ld`: Rust's builds stay the same to Cargo (the caches
    # still match), only the links are quicker. Its releases publish no checksum either.
    url=https://github.com/rui314/mold/releases/download/v3.0.0/mold-3.0.0-x86_64-linux.tar.gz
    sum=6c90d4a474c7c0409dfb575be03a5345878ac14fdba18de8b40fa58c60121189 strip=2 member=mold-3.0.0-x86_64-linux/bin/mold ;;
  *) sed -n '2,4p' "$0" >&2; exit 1 ;;
esac
dir=${RUNNER_TEMP:-/tmp}/ci-tools
mkdir -p "$dir"
curl -fsSL --retry 3 -o "$dir/$1.tar.gz" "$url"
echo "$sum  $dir/$1.tar.gz" | sha256sum -c - >/dev/null
tar -xzf "$dir/$1.tar.gz" -C "$dir" --strip-components "$strip" "$member"
[ -n "${GITHUB_PATH:-}" ] && echo "$dir" >>"$GITHUB_PATH"
if [ "$1" = mold ]; then
  sudo ln -sf "$dir/mold" "$(realpath /usr/bin/ld)"
  ld --version
fi
echo "$1 installed in $dir"
