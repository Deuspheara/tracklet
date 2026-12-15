set dotenv-load := true
set shell := ["bash", "-cu"]

default:
    @just --list

# Start the dev infrastructure (postgres, nats, minio-compatible storage, mailpit, toxiproxy, observability).
up:
    docker compose up -d --wait postgres nats minio mailpit temporal toxiproxy jaeger otel-collector prometheus grafana
    docker compose up minio-init

# Start infra plus 2 server replicas behind caddy (multi-instance fan-out), on :8081.
up-full:
    # (minio-init is a one-shot that exits 0, which `--wait` on the whole project reports as failure.)
    docker compose --profile full up -d --build --wait server1 server2 proxy postgres nats minio mailpit toxiproxy jaeger otel-collector prometheus grafana

down:
    docker compose --profile full down

reset-db:
    docker compose exec -T postgres psql -U tracklet -d postgres -c 'DROP DATABASE IF EXISTS tracklet WITH (FORCE)' -c 'CREATE DATABASE tracklet'
    just migrate

migrate:
    cargo run -q --release -p server -- --migrate-only

# Regenerate the committed offline query data (.sqlx/) from the migrated dev database (ADR 0013).
sqlx-prepare:
    DATABASE_URL=postgres://tracklet:tracklet@localhost:5432/tracklet cargo sqlx prepare --workspace -- --all-targets

# Fail if .sqlx/ is stale relative to the queries in the source.
sqlx-check:
    DATABASE_URL=postgres://tracklet:tracklet@localhost:5432/tracklet cargo sqlx prepare --workspace --check -- --all-targets

# 3 teams, 25 users, 2 agents, 10,000 issues, projects, cycles, labels, comments.
seed:
    cargo run --release -p seed -- --reset

# Run the server on localhost:8080 (dev login enabled, so it only listens on this machine).
server:
    DEV_AUTH=1 BIND_ADDR=127.0.0.1:8080 cargo run --release -p server

# Run the desktop app. Sign in with the seeded owner (ada0@demo.test) unless TRACKLET_EMAIL says otherwise.
desktop *ARGS:
    cargo run --release -p desktop -- {{ARGS}}

# Everything for the demo in one command: Docker, server, demo data, app (signed in).
demo:
    scripts/demo.sh

demo-stop:
    scripts/demo.sh stop

# macOS app bundle: target/bundle/Tracklet.app (release build, URL scheme, icon, ad-hoc signed; ADR 0018).
bundle:
    scripts/bundle.sh

# Same, then copy it to ~/Applications.
install-app:
    scripts/bundle.sh --install

test:
    cargo test --workspace

# Everything: bring up the DB-backed infra the integration tests need, then the whole workspace
# (unit, Postgres, UI-flow, MCP, seed and desktop layout snapshots). Refresh snapshots after an
# intentional UI change with: UPDATE_SNAPSHOTS=1 cargo test -p desktop snapshot
test-all:
    docker compose up -d --wait postgres nats minio temporal
    cargo test --workspace

# Agents and the billing preview in the browser, with stand-ins only: no key, no money, no GitHub.
agent-trial:
    scripts/agent_trial.sh

# Deterministic simulation: 1,000 seeds (fast). `just sim-long` runs 100,000.
sim:
    cargo run --release -p sim -- --seeds 1000
sim-long:
    cargo run --release -p sim -- --long

# Criterion micro-benchmarks plus the end-to-end latency and load benchmarks (server must be running).
bench:
    cargo bench -p sync_client -p store_sqlite -p protocol
    cargo run --release -p bench -- latency
    cargo run --release -p bench -- load

# Clients through toxiproxy: baseline, 3G, lossy, 30 s outage, flapping (server on :8080, proxy on :18080).
chaos:
    cargo run --release -p bench -- --url http://localhost:18080 chaos --profile all

# Turn on the commit checks (secrets, message format, formatting) for this clone.
hooks:
    git config core.hooksPath .githooks

lint:
    cargo fmt --all -- --check
    cargo clippy --workspace --all-targets -- -D warnings
    scripts/lint_tokens.sh
    scripts/lint_structure.sh
    scripts/lint_motion.sh
    scripts/lint_popovers.sh
    python3 -I scripts/code_map.py --check

# Fail if any two elements painted together share a GPUI element id (their clicks would be lost).
# Runs the desktop and ui tests against a patched copy of GPUI under target/id-audit.
check-ids:
    scripts/check_element_ids.sh

# Train the zstd dictionary from seed-like traffic.
train-dict:
    cargo run --release -p protocol --example train_dict

# Capture one screen: just capture team dark [state]
capture route="team" theme="dark" state="":
    TRACKLET_FIXED_NOW_MS=1750075200000 cargo run --release -p desktop -- --capture target/captures/{{route}}-{{theme}}.png --route {{route}} --theme {{theme}} --size 1440x900 {{ if state != "" { "--state " + state } else { "" } }}

capture-all:
    scripts/capture_all.sh

# Draw the busy screens offscreen with 10k issues; p50/p95/p99 frame and data times in target/bench/scroll.json.
bench-scroll:
    cargo run --release -p desktop -- --bench-scroll target/bench/scroll.json

# Regenerate docs/CODE_MAP.md from //! headers.
code-map:
    python3 -I scripts/code_map.py

# The browser app with hot reload on http://localhost:5173 (needs `just server`).
web:
    cd apps/web && bun install --frozen-lockfile && bun run dev

# Lint, types and tests of the browser app.
web-check:
    cd apps/web && bun install --frozen-lockfile && bun run check

# The web API only adds to what installed apps know since `base` (ADR 0024).
api-compat base="HEAD":
    python3 -I scripts/api_compat.py --self-test --base {{base}}

# The mobile apps (apps/mobile), all of them: generated files, format, static analysis, module
# rules, shared tests on both systems, Android's screenshot tests and lint, and both builds. Needs
# macOS.
mobile-check: mobile-lint
    cd apps/mobile && ./gradlew testAndroidHostTest iosSimulatorArm64Test :androidApp:assembleDebug :androidApp:checkReleaseSize
    just mobile-ios

# The mobile checks that need no device and no iOS toolchain.
mobile-lint:
    python3 apps/mobile/scripts/gen_design.py --check
    python3 -I apps/mobile/scripts/check_tokens.py
    cd apps/mobile && ./gradlew ktlintCheck detekt checkModuleRules :build-logic:test :androidApp:lintDebug

# The mobile app's main journeys against a running server with the development data and
# `DEV_AUTH=1` (`just seed`, `just server`). Needs macOS.
mobile-e2e server="http://127.0.0.1:8080":
    cd apps/mobile && TRACKLET_E2E={{server}} ./gradlew :shared:iosSimulatorArm64Test --tests '*JourneysTest' --rerun

# What is uploaded to the stores: `android`, `ios`, or `check` to build both unsigned
# (docs/mobile-release.md). Uploads nothing.
mobile-release what="check":
    scripts/mobile_release.sh {{what}}

# The iOS half of `mobile-check`, which CI runs on a Mac (the Android half runs on Linux).
mobile-ios-check:
    cd apps/mobile && ./gradlew iosSimulatorArm64Test
    just mobile-ios

# After a dependency changes (libs.versions.toml, a plugin, Gradle): the sha256 of each file Gradle
# downloads, which every build then checks (apps/mobile/gradle/verification-metadata.xml). Runs
# what CI and the releases run, so needs macOS, in an empty Gradle home as CI starts with: Gradle
# does not record a file it finds already resolved. Entries are added, never removed: the
# Linux-only files (aapt2's, Kotlin/Native's) stay; add a new one by hand when CI names it.
mobile-verification:
    cd apps/mobile && home=$(mktemp -d) && trap 'rm -rf "$home"' EXIT && GRADLE_USER_HOME=$home ./gradlew --no-daemon --write-verification-metadata sha256 --no-configuration-cache --no-build-cache ktlintCheck detekt checkModuleRules :build-logic:test :androidApp:lintDebug testAndroidHostTest :androidApp:assembleDebug :androidApp:checkReleaseSize :androidApp:bundleRelease iosSimulatorArm64Test :shared:linkReleaseFrameworkIosArm64 :shared:iosLicences :baselineprofile:assemble

# Format the mobile app's Kotlin.
mobile-format:
    cd apps/mobile && ./gradlew ktlintFormat

# Draw Android's screenshot pictures anew. Look at what changed before committing.
mobile-screenshots:
    cd apps/mobile && ./gradlew testAndroidHostTest -Precord

# The Android debug APK.
mobile-android:
    cd apps/mobile && ./gradlew :androidApp:assembleDebug

# Generate the Xcode project and build the iOS app for the simulator.
mobile-ios-audit device="iPhone 17":
    cd apps/mobile/iosApp && xcodegen generate -q && xcodebuild test -project Tracklet.xcodeproj -scheme Tracklet -destination 'platform=iOS Simulator,name={{device}}' -derivedDataPath ../build/ios -only-testing:TrackletUITests/AccessibilityAudit -collect-test-diagnostics never -quiet

# Start time and a long list on an optimised build already signed in to a large workspace.
mobile-ios-measure device="iPhone 17":
    cd apps/mobile/iosApp && xcodegen generate -q && xcodebuild test -project Tracklet.xcodeproj -scheme Tracklet -configuration Release -destination 'platform=iOS Simulator,name={{device}}' -derivedDataPath ../build/ios -only-testing:TrackletUITests/Measurements -collect-test-diagnostics never

mobile-ios:
    cd apps/mobile/iosApp && xcodegen generate -q && xcodebuild -project Tracklet.xcodeproj -scheme Tracklet -configuration Debug -destination 'generic/platform=iOS Simulator' -derivedDataPath ../build/ios build -quiet
