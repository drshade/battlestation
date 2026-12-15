# Roadmap

## Current baseline

The packaged Noctalia shell supports workspace dragging and selecting the
current name when the rename dialog opens. See [shell setup](setup/noctalia-00-shell.md)
and [plugin setup](setup/noctalia-00-plugins.md).

The workspace plugin shares a single `bsctl status --stream --format json`
feed across bars. The Deck handles human requests and the Switchboard routes
messages between linked sessions. Session discovery and status waits are
available through both the CLI and MCP. Keep protocol details in
[the bsctl contract](ctl/src/lib.rs).

## Open

- **Deck delivery.** The panel can wake a live session and focus its window.
  Investigate resuming an ended session and escalating unanswered requests
  when the user is away. Keep the queue usable without a coordinating agent.
- **OpenCode.** Check which hooks provide session and tool events before
  wiring them to `bsctl agents set`. Verify identity, cleanup and the
  workspace widget's fallback presentation.
- **KDE Connect.** Evaluate a catalog bar plugin for phone integration.

## Parked

- Consider a coordinating agent in a special workspace once the human
  workflow is settled.
- Add a Luau test harness if panel complexity warrants it. If the workspace
  plugin moves to its own repo, keep bsctl as the boundary for state access.
- Consider CI for secret scanning, shell linting, Stow simulation and Rust
  tests. Review unmanaged configuration with `make drift` before adopting it.
- Keep display recovery usable without a working bsctl binary. Normal display
  operations can move into bsctl as they prove reliable.

## Known limitation

Hyprland animations and four-finger gestures follow workspace IDs. Dragging
pills changes their display order, so the two orders can disagree.
