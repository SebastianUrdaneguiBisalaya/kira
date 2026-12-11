# Contributing to Kira

Thanks for your interest. Kira is intentionally small: few features, done well. Please open an issue before working on a new one, so your effort is not wasted.

By participating you agree to the [Code of Conduct](CODE_OF_CONDUCT.md).

## Priorities

When two goals conflict, the earlier one wins:

1. Data safety: never lose or damage the user's code
2. Performance: startup time, memory and disk
3. Interface quality
4. Features

## Setup

Install [Rust](https://rustup.rs), [Bun](https://bun.sh), [CMake](https://cmake.org) and the [Tauri prerequisites](https://tauri.app/start/prerequisites/) (on Linux, also `libasound2-dev`), then:

```sh
make install
make dev
```

## Workflow

1. Open or pick an issue.
2. Branch from `main`: `type/<issue-number>-short-title`, for example `feat/12-usage`.
3. Write [Conventional Commits](https://www.conventionalcommits.org).
4. Run `make check`.
5. Open a pull request whose description ends with `Closes #<issue-number>`.

Keep each pull request about one thing.

## Code

[AGENTS.md](AGENTS.md) holds every convention. The essentials:

**General**

- Code, comments, documentation, issues and commits are in English.
- Dependency versions are exact. npm versions go in the root Bun catalog.
- Justify each new dependency.

**Rust**

- Business logic goes in `crates/`, with no Tauri dependency. Tauri commands only validate, call a crate and map the error.
- No `unwrap`, `expect` or `panic!` outside tests.
- Every public item is documented.
- Never block the async runtime. Bound every buffer. Leave no orphan process.

**TypeScript**

- `invoke` is only called inside `packages/ipc`.
- No business logic and no hardcoded user-facing strings in the interface.
- Style with theme tokens, in both light and dark.

## Tests

Rust only. Test what would break the app or lose data. Tests never use a real provider account: use fixtures, temporary repositories and in-memory databases.

If you change a type that crosses to TypeScript, run `make bindings` and commit the result.

## Providers

A new agent is a new crate that implements the driver trait in `kira-core`. Nothing specific to a provider may leak outside it. Kira runs the user's unmodified CLI and never handles their credentials.

## Security

Do not report vulnerabilities in public issues. See [SECURITY.md](SECURITY.md).
