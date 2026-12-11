<div align="center">

<img src="public/kira-logo.svg" alt="Kira logo" width="104" />

# Kira

**A fast, local-first desktop environment for coding with agents.**

![Beta](https://img.shields.io/badge/status-beta-yellow)
![Version](https://img.shields.io/badge/version-0.1.0-blue)
![Platforms](https://img.shields.io/badge/platform-macOS%20%7C%20Windows%20%7C%20Linux-lightgrey)

[Features](#features) · [Install](#install) · [Stack](#stack) · [Development](#development) · [Contributing](CONTRIBUTING.md) · [Security](SECURITY.md)

</div>

---

Kira is a clean interface over the coding agent you already have installed. Run several sessions side by side, follow what each agent does, review its changes and ship them, without leaving the app.

It runs your own agent CLI ([Claude Code](https://code.claude.com/docs) first) with your own sign-in. No account, no telemetry, and your provider credentials are never read or stored.

## Features

**Agent sessions**

- Parallel sessions across projects, each in the project folder or in its own git worktree
- Live view of subagents, with the option to stop them
- Per-session model and permission mode: ask, auto-accept edits or plan
- `@` file mentions, `/` commands and skills, and image attachments
- Token and cost usage per session
- System notifications when an agent finishes or needs your approval

**Git and GitHub**

- Status, diffs, commits, branches and worktrees
- Issues and pull requests: create, edit, comment, close and merge
- GitHub Actions: runs, job progress, logs, re-run and cancel
- Browse, search, clone, create and delete your repositories

**Desktop**

- Integrated terminal
- Open any project in VS Code, Cursor, Zed and other editors
- Signed in-app updates

Nothing destructive happens on its own: merging, deleting a repository or discarding uncommitted work always requires your confirmation.

## Install

Installers are distributed through [GitHub Releases](https://github.com/SebastianUrdaneguiBisalaya/kira/releases).

| System | File |
| --- | --- |
| macOS, Apple Silicon | `Kira_<version>_macos-apple-silicon.dmg` |
| macOS, Intel | `Kira_<version>_macos-intel.dmg` |
| Windows | `Kira_<version>_windows-x64.exe` |
| Linux | `Kira_<version>_linux-x64.AppImage` |
| Debian and Ubuntu | `Kira_<version>_linux-x64.deb` |

### Requirements

- [Claude Code](https://code.claude.com/docs), installed and signed in
- `git`
- [GitHub CLI](https://cli.github.com) (`gh`), signed in, for GitHub features

### First launch

Kira is not signed with an Apple or Microsoft certificate, so your system warns you once.

<details>
<summary><b>macOS</b></summary>

1. Open the `.dmg` and drag Kira to Applications.
2. Open Kira and close the warning.
3. Go to **System Settings → Privacy & Security** and click **Open Anyway**.

If macOS says the app is damaged, run:

```sh
xattr -dr com.apple.quarantine /Applications/Kira.app
```

</details>

<details>
<summary><b>Windows</b></summary>

Run the `.exe`. On **Windows protected your PC**, click **More info**, then **Run anyway**.

</details>

<details>
<summary><b>Linux</b></summary>

```sh
# AppImage
chmod +x Kira_*_linux-x64.AppImage
./Kira_*_linux-x64.AppImage

# Debian and Ubuntu
sudo apt install ./Kira_*_linux-x64.deb
```

</details>

## Stack

| Layer | Technology |
| --- | --- |
| Desktop shell | [Tauri 2](https://tauri.app) |
| Interface | React, TypeScript, Vite, Tailwind CSS, shadcn/ui |
| Core | Rust (edition 2024), Tokio |
| Storage | SQLite |
| Tooling | Bun workspaces, Cargo workspace, oxlint, oxfmt |

### Architecture

All business logic lives in Rust crates that know nothing about the UI. Providers are drivers behind a single trait, so adding another agent does not touch the rest of the app. TypeScript types are generated from Rust.

| Path | Responsibility |
| --- | --- |
| `apps/desktop` | React interface and Tauri shell |
| `packages/ui` | Shared components and theme |
| `packages/ipc` | Typed bridge between the interface and Rust |
| `packages/i18n` | English and Spanish translations |
| `crates/kira-core` | Shared types and the agent driver trait |
| `crates/kira-claude` | Claude Code driver |
| `crates/kira-sessions` | Concurrent session manager |
| `crates/kira-storage` | Local database |
| `crates/kira-git` | Git, worktrees and GitHub |
| `crates/kira-terminal` | Integrated terminal |
| `crates/kira-system` | External editors and system settings |
| `crates/kira-voice` | Local dictation |

## Development

You need [Rust](https://rustup.rs), [Bun](https://bun.sh), [CMake](https://cmake.org) and the [Tauri prerequisites](https://tauri.app/start/prerequisites/). On Linux, also the ALSA headers (`libasound2-dev`).

```sh
make install   # install dependencies
make dev       # run the app
make check     # every check required before a pull request
```

Run `make help` for all commands. See [CONTRIBUTING.md](CONTRIBUTING.md) before opening a pull request, and [docs/releasing.md](docs/releasing.md) to publish a version.

## License

[Apache 2.0 with the Commons Clause](LICENSE): you can use, modify and share Kira, but not sell it.

Kira is an independent project, not affiliated with or endorsed by any AI provider.
