# Kira desktop

The desktop app of [Kira](../../README.md): a React interface in a [Tauri 2](https://tauri.app) shell.
Business logic lives in the Rust [crates](../../crates), not here.

## Development

Run from the repository root:

```sh
bun install
make dev
```

| Command | What it does |
| --- | --- |
| `make dev` | The app, with hot reload |
| `make web` | Only the interface, in the browser |
| `make build` | Installers for this system |
| `make bindings` | Regenerate the TypeScript types from Rust |
| `make check` | Every check required before a pull request |

## Structure

```
src/
  pages/        one file per page
  layouts/      layouts shared by pages
  features/     one folder per feature
  components/   shared by several features
  hooks/  lib/  shared by several features
src-tauri/      thin commands, state and wiring
```

## Rules

- The interface calls Tauri only through [`@kira/ipc`](../../packages/ipc).
- Components and theme come from [`@kira/ui`](../../packages/ui); text from [`@kira/i18n`](../../packages/i18n).
- See [AGENTS.md](../../AGENTS.md) for the full conventions.
