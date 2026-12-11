# Kira

A minimal, local-first desktop ADE (agentic development environment) for macOS, Windows and Linux.

Kira is a clean chat interface over the coding agent you already have installed. Run several sessions in parallel, each in its own git worktree if you want, watch subagents work, and review changes before you merge them.

> Early development.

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

## Install

Download your file from the [latest release](https://github.com/SebastianUrdaneguiBisalaya/kira/releases/latest).

| System | File |
| --- | --- |
| macOS, Apple Silicon (M1 or newer) | `Kira_<version>_macos-apple-silicon.dmg` |
| macOS, Intel | `Kira_<version>_macos-intel.dmg` |
| Windows | `Kira_<version>_windows-x64.exe` |
| Linux, any distribution | `Kira_<version>_linux-x64.AppImage` |
| Debian and Ubuntu | `Kira_<version>_linux-x64.deb` |

Kira is not signed with an Apple or Microsoft certificate, so your system warns you the first time. Later updates install from inside the app.

### macOS

1. Open the `.dmg` and drag Kira to Applications.
2. Open Kira. macOS blocks it: close the message.
3. Go to **System Settings → Privacy & Security**, scroll down and click **Open Anyway**.

If macOS says the app is damaged, run `xattr -dr com.apple.quarantine /Applications/Kira.app` and open it again.

### Windows

Run the `.exe`. In the **Windows protected your PC** screen, click **More info**, then **Run anyway**.

### Linux

AppImage:

```sh
chmod +x Kira_*_linux-x64.AppImage
./Kira_*_linux-x64.AppImage
```

Debian and Ubuntu:

```sh
sudo apt install ./Kira_*_linux-x64.deb
```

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
