# Kira

A minimal, local-first desktop ADE (agentic development environment) for macOS, Windows and Linux.

Kira is a clean chat interface over the coding agent you already have installed. Run several sessions in parallel, each in its own git worktree if you want, watch subagents work, and review changes before you merge them.

> Early development. There is no release yet.

## How it works

Kira runs your installed agent CLI (Claude Code first) with your own sign-in. It never asks for, reads or stores your provider credentials. Your usage is billed and limited by your own plan.

Kira is an independent project, not affiliated with or endorsed by any AI provider.

## Requirements

To use Kira:

- [Claude Code](https://code.claude.com/docs), installed and signed in
- `git`
- [GitHub CLI](https://cli.github.com) (`gh`), signed in, for issues and pull requests

To build it:

- [Rust](https://rustup.rs) (stable, edition 2024)
- [Bun](https://bun.sh)
- [Tauri system dependencies](https://tauri.app/start/prerequisites/)

## Development

```sh
make install
make dev
```

Run `make help` to list every command, and `make check` before opening a pull request. See [CONTRIBUTING.md](CONTRIBUTING.md).

## Project layout

| Path | Content |
| --- | --- |
| `apps/desktop` | React UI and Tauri shell |
| `packages/ui` | Shared components and theme |
| `crates/` | Rust business logic |

## License

See [LICENSE](LICENSE).
