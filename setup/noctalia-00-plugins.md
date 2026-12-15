# Noctalia plugins

Two kinds, by where the code lives:

- **Homegrown** (`battlestation/*`): source is this repo, under the `noctalia`
  package at `.local/share/noctalia/plugins/<name>/` — the shell's *local*
  plugin source. Stowing deploys them; `plugins.toml` enables them by id.
  Nothing else lives in that directory, so there is no ignore-list to keep.
- **Catalog** (`noctalia/*`, community ids): enabled by id in `plugins.toml`,
  fetched into `~/.local/state/noctalia/plugins/` by the shell on first start
  (needs network once). Never tracked — the id in `plugins.toml` is the whole
  registration.

**Fresh machine:** nothing beyond stowing. The first shell start clones the
catalogs and installs the enabled catalog plugins.

The vendored `battlestation/keybind-cheatsheet` uses its own ID because
enabling a catalog plugin replaces its installed files. The community
version needs at least 0.3.0 for modifier labels and numbered shortcuts
([upstream changes](https://github.com/noctalia-dev/community-plugins/pull/903)).
A disabled plugin can still report an old installed version after
`noctalia msg plugins update community`. Check the source's `catalog.toml`
for the available version. When switching, check the GUI overrides for
both the enabled list and the bar widget ID.

Writing one: `plugin.toml` manifest + Luau entry scripts; the API reference is
`noctalia.d.luau` in the official-plugins repo. Reload after any edit with
`noctalia msg plugins disable <id>` then `enable <id>`: the shell's hot reload
watches the stowed symlink, not the repo file an editor replaces.
Run `noctalia plugins lint <dir>` on the source directory in the repo.
Linting the stowed directory can flag its symlink targets as external.
`noctalia msg plugins list` shows load state. The shell log
(`~/.cache/noctalia/noctalia.log`) carries `[luau]` errors with the entry name.

Settings: typed `[[setting]]` entries in the manifest become the plugin's
settings UI; the stowed values live in `plugins.toml` under
`[plugin_settings."<id>"]`. GUI edits go to `~/.local/state/noctalia/settings.toml`
instead and shadow the stowed ones (see AGENTS.md gotchas).
