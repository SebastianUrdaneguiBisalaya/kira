# Contributing to Kira

Thanks for your interest. Kira is intentionally small: few features, done well. Please open an issue before working on a new one, so your effort is not wasted.

By participating you agree to the [Code of Conduct](CODE_OF_CONDUCT.md).

## Priorities

When two goals conflict, the earlier one wins:

1. Data safety: never lose or damage the user's code
2. Performance: startup time, memory and disk
3. Interface quality
4. Features

## Get the code

Fork the repository and clone your fork. With the [GitHub CLI](https://cli.github.com):

```sh
gh repo fork SebastianUrdaneguiBisalaya/kira --clone
cd kira
```

Or fork it on GitHub and use `git`, replacing `<your-user>`:

```sh
git clone https://github.com/<your-user>/kira.git
cd kira
git remote add upstream https://github.com/SebastianUrdaneguiBisalaya/kira.git
```

## Prerequisites

| Tool | Notes |
| --- | --- |
| [Rust](https://rustup.rs) | CI builds with 1.100.1 |
| [Bun](https://bun.sh) | CI builds with 1.4.2 |
| [CMake](https://cmake.org) | Builds the dictation engine |
| `git` and [`gh`](https://cli.github.com) | `gh auth login` for GitHub features |
| [Claude Code](https://code.claude.com/docs), [Codex](https://github.com/openai/codex), [Antigravity CLI](https://antigravity.google/docs/cli/install) or [OpenCode](https://opencode.ai/docs) | Installed and signed in, to use the app |

You also need the [Tauri prerequisites](https://tauri.app/start/prerequisites/) of your system:

- **macOS:** `xcode-select --install`
- **Windows:** Microsoft C++ Build Tools and WebView2
- **Linux (Debian and Ubuntu):**

  ```sh
  sudo apt-get install libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev patchelf libasound2-dev
  ```

## Run it

```sh
make install   # bun install and cargo fetch
make dev       # the desktop app, with hot reload
make web       # only the interface, in the browser
make www       # the landing page and docs, at http://localhost:3000
make build     # installers for your system
make help      # every command
```

On Windows without `make`, run what each target runs, as written in the [Makefile](https://github.com/SebastianUrdaneguiBisalaya/kira/blob/main/Makefile): for example `bun run dev` for `make dev`.

`make dev` runs as "Kira Dev", with its own data folder: it does not share sessions, worktrees or settings with an installed Kira. A project added to both is still the same Git repository.

## Workflow

1. Open or pick an [issue](https://github.com/SebastianUrdaneguiBisalaya/kira/issues).
2. Update `main` and branch from it, named `type/<issue-number>-short-title`:

   ```sh
   git checkout main
   git pull upstream main
   git checkout -b feat/12-usage
   ```

3. Make the change and run `make check`.
4. Commit with [Conventional Commits](https://www.conventionalcommits.org):

   ```sh
   git add -p          # review what goes in; `git add <file>` for new files
   git commit -m "feat(usage): show the cost of a session"
   ```

5. Push to your fork and open a pull request whose description ends with `Closes #<issue-number>`:

   ```sh
   git push -u origin feat/12-usage
   gh pr create --repo SebastianUrdaneguiBisalaya/kira
   ```

Keep each pull request about one thing. If you cloned without forking, `upstream` is `origin`.

## Checks

Run everything before opening a pull request:

```sh
make check
```

It runs these, which you can also run one by one:

| Command | Runs |
| --- | --- |
| `make lint` | `bun run lint` |
| `make format-check` | `bun run format:check` and `cargo fmt --all --check` |
| `make typecheck` | `bun run typecheck` |
| `make clippy` | `cargo clippy --workspace --all-targets -- -D warnings` |
| `make test` | `cargo test --workspace` |

`make format` fixes the formatting.

## Tests

Tests are Rust only; there are no frontend tests.

```sh
cargo test --workspace                        # everything
cargo test -p kira-git                        # one crate
cargo test -p kira-git worktree               # tests whose name contains "worktree"
cargo test -p kira-git worktree -- --nocapture  # showing their output
```

The crates are `kira-core`, `kira-claude`, `kira-codex`, `kira-acp`, `kira-antigravity`, `kira-opencode`, `kira-sessions`, `kira-mcp`, `kira-storage`, `kira-git`, `kira-terminal`, `kira-system`, `kira-voice` and `kira-desktop` (the Tauri shell).

Test what would break the app or lose data. Tests never use a real provider account: use fixtures, temporary repositories and in-memory databases.

If you change a type that crosses to TypeScript, run `make bindings` and commit the result.

## Dependencies

- Versions are exact: no `^` or `~` in npm, `=x.y.z` in Cargo.
- npm versions live only in the Bun catalog of the root `package.json`; packages use `catalog:`.
- Cargo versions live in `[workspace.dependencies]`.
- Justify each new dependency.
- New UI components come from shadcn: `make ui-add c="switch tabs"`.

## Code

[AGENTS.md](AGENTS.md) holds every convention. The essentials:

**General**

- Code, comments, documentation, issues and commits are in English.

**Rust**

- Business logic goes in `crates/`, with no Tauri dependency. Tauri commands only validate, call a crate and map the error.
- No `unwrap`, `expect` or `panic!` outside tests.
- Every public item is documented.
- Never block the async runtime. Bound every buffer. Leave no orphan process.

**TypeScript**

- `invoke` is only called inside `packages/ipc`.
- No business logic and no hardcoded user-facing strings in the interface.
- Style with theme tokens, in both light and dark.

## Providers

A new agent is a new crate that implements the driver trait in `kira-core`. Nothing specific to a provider may leak outside it. Kira runs the user's unmodified CLI and never handles their credentials.

## Security

Do not report vulnerabilities in public issues. See [SECURITY.md](SECURITY.md).
