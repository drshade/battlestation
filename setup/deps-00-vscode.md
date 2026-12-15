# Code - OSS

## Haskell formatting

Install the standalone formatter and its editor integration. Some Haskell
Language Server builds omit the stylish-haskell plugin. The extension runs
the formatter from `$HOME/.cabal/bin` because GUI launches can omit that
directory from `PATH`.

```sh
cabal install stylish-haskell
code --install-extension simkimsia.custom-local-formatters
```
