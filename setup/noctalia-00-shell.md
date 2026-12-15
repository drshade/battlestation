# Noctalia (the desktop shell)

`noctalia` arrives with the `cachyos-hypr-noctalia` meta (manifest:
`packages/pacman-base.txt`); Hyprland's `autostart.lua` starts it. Config is
every `*.toml` in `~/.config/noctalia/` (stowed), merged alphabetically and
hot-reloaded on save; `noctalia config validate` checks it.

Runtime state the shell owns (not stowed, machine-local):

- `~/.local/state/noctalia/settings.toml` — GUI overrides; shadow the stowed
  TOML (AGENTS.md gotchas). `state.toml` beside it is unrelated runtime state.
- `~/.local/state/noctalia/plugins/` — catalog plugin checkouts.
- `~/.cache/noctalia/noctalia.log` — the log (rotates at 1 MiB).

Theme templates (`theme.toml`, `[theme.templates] builtin_ids`) write real
files into the themed apps' config dirs on every palette change — derived
output, gitignored where it lands inside a stowed package. `noctalia theme
--list-templates` lists the ids.

Restart with `Hyper+Backspace` (`scripts/restart-shell.sh`, which waits out
the single-instance lock). `noctalia msg --help` lists every IPC verb the
keybinds use; `noctalia msg panel-toggle <bogus>` prints the live panel ids.

## Switching from a local build to the packaged shell

Use the packaged shell from [v5.8.0](https://github.com/noctalia-dev/noctalia/releases/tag/v5.8.0)
onward. The workspace rename dialog uses its `selectAll` input property.
Bar drag-and-drop requires plugin API 38 (v5.4.0).

Check `/usr/bin/noctalia --version` directly. A local build in `~/.local/bin`
takes precedence on PATH for both autostart and `restart-shell.sh`. Keep
that override until the installed package reaches v5.8.0.

Back up state before the first launch. A newer shell can migrate
`settings.toml` to a format the older build rejects. Move only the local
binary and assets aside so the stowed plugins stay in place.

```sh
backup=$(mktemp -d "$HOME/noctalia-backup.XXXXXXXX") &&
  cp -a ~/.local/state/noctalia "$backup/state" &&
  mv ~/.local/bin/noctalia "$backup/noctalia" &&
  mv ~/.local/share/noctalia/assets "$backup/assets"
```

Restart with `Hyper+Backspace`. Verify workspace dragging and that typing
in the rename dialog replaces the selected name.

## Leftovers from a Quickshell-era install

The v4 shell and its runtime are separate packages; drop them and their state
once v5 is confirmed working:

```sh
sudo pacman -Rns noctalia-shell noctalia-qs
rm -rf ~/.config/noctalia/plugins ~/.config/noctalia/colors.json ~/.config/noctalia/colorschemes
```
