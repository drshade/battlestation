# board/ — the Battlestation menu-bar app (macOS)

The macOS surface for bsctl's world: a menu-bar status item (one dot per
live agent, the open-asks count) and a window with three tabs:

- **Board** — one lane per battlespace in bs order, a card per lead agent
  session with its subagent squad, and its open asks inline: a preview of
  the body (click to read it all), the option buttons and a one-line reply,
  so most answers never need the Deck. A lane with something waiting is
  outlined. The Switchboard's links are drawn between agents. Drag a lane
  title to reorder (`ws map set`), double-click to rename (`ws name set`),
  click an agent to jump to its window (`ws focus --session`), "Link
  agents" to wire two named agents (`comms link|unlink`).
- **Deck** — the asks queue as an inbox: a one-line-per-ask list (filter by
  agent from the strip above it), and the selected ask always open beside
  it with its Markdown body, options, reply draft, Trigger/Enqueue, note
  tags, dismiss and reopen. Keyboard, all on ⌘ so typing a reply never
  fires one: ⌘J/⌘K move, ⌘1–9 pick an option, ⌘R reply, ⌘↵ send, ⌘E
  dismiss, ⌘G jump. An agent holds one card at a time — posting again
  revises it (marked "revised", and its banner re-posted). The counterpart of the Linux panel
  (`Panel.qml`, asks mode).
- **Links** — the Switchboard as a matrix.

Each ask that lands on the Deck also posts a macOS notification banner,
with Reply (and one button per option) answering it in place through the
same verbs as the Deck tab, and a click opening it there. The banner is
withdrawn once the ask is answered anywhere. Asks already queued when the
app starts are not announced. macOS asks once whether to allow
notifications; they are managed under System Settings → Notifications →
Battlestation.

It holds no state: it follows `bsctl status --format json --stream` and every
gesture is a bsctl verb, so it can never disagree with the bar on Linux.
`battlestation://board|deck|links` opens a tab (the skhd keybinds use it).

`make build` compiles it (SwiftPM, Xcode command line tools), bundles it with
the harness glyphs from the bar plugin's `assets/` (their one source of
truth) and installs `~/Applications/Battlestation.app`; the stowed launchd
agent in `stow/home-darwin/board` starts it at login.

Layout check without a display: render any tab from a captured world —

```sh
bsctl status --format json > /tmp/world.json
BATTLESTATION_ASSETS=<plugin>/assets swift run --package-path board \
  Battlestation --snapshot /tmp/world.json /tmp/board.png board [dark]
```

(`Fixtures/world.json` is a sample world exercising every feature.)
