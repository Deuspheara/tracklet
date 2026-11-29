# ADR 0017: Linux build of the workspace and the GPUI desktop crate

Status: accepted

## Context

Only macOS was exercised. `gpui-pre` 0.3.14 pulls `gpui-pre-linux` / `gpui-pre-wgpu` (Wayland, X11/xcb,
Vulkan, xkbcommon, fontconfig, freetype, ALSA) on Linux, and the `capture` feature (default) enables
`gpui/test-support` for offscreen rendering (ADR 0010), which was written against Metal.

## Decision

`Dockerfile.linux` (builder `rust:1-bookworm`, `SQLX_OFFLINE=true`) installs the GPUI dev packages
(`libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libx11-xcb-dev libxcb1-dev libxcb-render0-dev
libxcb-shape0-dev libxcb-xfixes0-dev libfontconfig-dev libfreetype-dev libvulkan-dev libasound2-dev
libdrm-dev libgbm-dev` plus `cmake clang pkg-config libssl-dev`) and has two targets:

- `check`: `cargo check --workspace`
- `release`: `cargo build --release -p desktop`, copying the binary to `/tracklet`

```
docker build -f Dockerfile.linux --target check   -t tracklet-linux-check .
docker build -f Dockerfile.linux --target release -t tracklet-linux .
```

## Result

Both targets succeed on linux/aarch64 (Docker Desktop on Apple silicon) with no source changes: the
macOS-only code (`objc2`, the Metal/window helpers in `capture.rs`, `attach.rs`, the macOS-only branch in
`notify.rs`) was already behind `cfg(target_os = "macos")` with `not(...)` fallbacks, and `capture`'s
`test-support` compiles on Linux. `cargo check --workspace`: 49 s cold; `cargo build --release -p desktop`:
2 m 15 s with dependencies cold; the result is an ELF aarch64 binary (49 MB, dynamically linked).

## Not verified

- The binary was not run: no Wayland/X11 display or Vulkan device in the container, so `--capture`
  (which uses the test-support platform, not Metal, on Linux) was not exercised and its output on
  Linux is unreviewed. Notifications are macOS-only (`notify.rs`) and are no-ops on Linux.
- x86_64 was not built (aarch64 only); the same package list is used by `.github/workflows/ci.yml`.
