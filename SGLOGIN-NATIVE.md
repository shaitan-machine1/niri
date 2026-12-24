# Native session integration

This fork retains upstream Niri history and notices, based on
`6072f67d9fe0f1c1182f72cc5d4f2ca5f047bf9e` from
<https://github.com/niri-wm/niri>. The native session/power additions are
GPL-3.0-only (`LICENSES/GPL-3.0-only.txt`); upstream contributions retain their
original GPL-3.0-or-later notices. Native additions include
`src/utils/session.rs`, native preparation observation, authority/child handling,
managed logout and associated tests.

Build against the maintained native C libseat, selected through pkg-config.
Rust SDK dependencies are pinned to public revisions in `Cargo.toml` and
`Cargo.lock`; no sibling checkout is used.

The native per-login profile executes `niri --session` directly under s6, not
`resources/niri-session` or a shared systemd/dinit user service. That upstream
launcher imports an entire login environment and is not an authority-delegating
entrypoint. Do not use it with a retained native authority. The profile publishes
private atomic display metadata, skips shared-manager environment/readiness
updates, and requests `sglogin-session-stop` on confirmed intentional Quit.
Crashes remain supervisor restart events. Standalone behavior remains available
outside the managed profile.

Niri protects the original authority descriptor close-on-exec before startup and
strips authority/seat transport markers from applications. Native power facts use
an independent public observer with caller-driven dispatch; reconnection does not
replay effects. Kernel power keys and machine lid policy belong to seat-powerd.
Compositor VT switching through libseat is unsupported and has no direct-VT
fallback.

Workspace tests and recorded/private-bus fixtures are not physical DRM/input,
Wayland-lock or suspend acceptance.
