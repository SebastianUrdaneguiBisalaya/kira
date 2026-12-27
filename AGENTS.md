# Kira

Minimal, fast, local-first desktop ADE (agentic development environment) for macOS, Windows and Linux. A chat-first UI over the coding agents the user already has installed. Built for one developer's daily workflow: few features, done well.

Priorities, in order: data safety (never lose or damage the user's code), performance (startup, RAM, disk), UI quality, features.

## Product

- Several independent agent sessions run in parallel, across projects and within one project.
- Each session runs in the project folder or in its own git worktree (chosen at creation; worktree by default if another session is active).
- The agent orchestrates its own subagents; Kira shows them live and can stop them.
- The agent can also give tasks to other agents through Kira's tools, on its own or because the user mentions them (`@codex`) in a message, which always goes whole to the agent of the session. Kira runs them as children of the session: they never have more permissions than it, cannot start others and end with it. Those that change files work in their own git worktree.
- Per-session model and permission mode: ask (default), auto-accept edits, plan.
- Git and GitHub through the user's `git` and `gh`: issues and pull requests can be created, edited and merged from the app. A merge happens only when the user confirms it in the UI; Kira never merges on its own and never bypasses branch protections.
- Also: session search and states (working, waiting, done), integrated terminal, `@` files, `/` commands, image attachments, token and cost usage, notifications, open in external editor.
- No code editor, no visual pipeline builder. Do not add features nobody asked for.
- UI follows `ui-reference/` (local, not committed), keeping only what is listed here.

## Providers

- Business logic is provider-agnostic. A provider is a driver behind the trait in `kira-core`; there is one for Claude (`kira-claude`), one for Codex (`kira-codex`), one for Antigravity (`kira-antigravity`) and one for OpenCode (`kira-opencode`). What drivers of CLIs that speak the Agent Client Protocol share is in `kira-acp`.
- No provider-specific type or assumption outside its driver crate. Drivers declare capabilities; the UI hides what is unsupported.
- Run the user's installed, unmodified CLI. Never offer a provider login, never read, store or forward provider credentials, never disable a CLI auth method.
- Never use a provider's name or logo as part of Kira's brand. Showing them to identify a model is fine.
- Claude's terms: <https://code.claude.com/docs/en/legal-and-compliance>.

## Stack

- Desktop: Tauri 2 (stable), React, TypeScript, Vite, Tailwind CSS, shadcn.
- Business logic: Rust (edition 2024).
- Landing: Next.js.
- JS package manager: Bun.

## Structure

```
apps/
  desktop/          # React UI
    src/
      pages/        # one file per page, each inside a layout
      layouts/      # layouts shared by pages (menu bar, sidebar, panel)
      features/     # one folder per feature: its page, components and hooks
      components/   # components shared by several features
      hooks/        # hooks shared by several features
      lib/          # functions shared by several features
    src-tauri/      # Tauri shell: commands, state, wiring only
  www/              # Next.js landing
crates/             # Rust business logic, no Tauri dependency
  kira-core/        # shared types, errors, agent driver trait, pagination
  kira-claude/      # Claude driver
  kira-codex/       # Codex driver
  kira-acp/         # Agent Client Protocol client, shared by drivers
  kira-antigravity/ # Antigravity driver
  kira-opencode/    # OpenCode driver
  kira-storage/     # SQLite: projects, sessions, history, usage
  kira-sessions/    # concurrent session manager
  kira-mcp/         # local MCP server that offers Kira's tools to the agents
  kira-git/         # git, worktrees, GitHub through gh
  kira-terminal/    # PTY
  kira-system/      # open external editors and system settings
  kira-voice/       # local dictation
packages/
  ui/               # shadcn components and theme
  i18n/             # all translations (English, Spanish), typed, no i18n library
  ipc/              # the only TypeScript that calls Tauri
Cargo.toml          # virtual workspace, [workspace.dependencies]
package.json        # Bun workspaces and version catalog
tsconfig.base.json  # extended by every TS project
```

Do not create empty crates or packages ahead of use.

## Workflow

- For any issue, commit or pull request, use the `github` skill (`.claude/skills/github/`). No exceptions.
- Build backend (crates) first, then connect it to the UI.
- Use the LSP tool (rust-analyzer) for definitions and references before text search.

## Dependencies

- Never install or download anything (crates, npm packages, tools, plugins, Docker images). This includes `cargo add`, `bun add`, `bun install`, scaffolding CLIs and builds that would fetch new dependencies.
- List what is needed with the exact command, then wait until the user confirms it is installed.
- Versions are exact: no `^` or `~` in npm, `=x.y.z` in Cargo.
- npm versions live only in the root Bun catalog; packages reference them with `catalog:`.
- One `node_modules` at the root (hoisted linker, see `bunfig.toml`).
- Never add or download Playwright or Puppeteer. The user does all visual testing of the desktop app.

## Language and documentation

- Code, comments, documentation, issues, commits and pull requests are in English.
- Documentation is short and clear, in Rust and TypeScript alike. Rust documentation is mandatory.

## Rust

- `cargo fmt` and `cargo clippy --workspace --all-targets -- -D warnings` pass.
- No `unwrap`, `expect` or `panic!` outside tests. `thiserror` for errors, `?` to propagate.
- No `unsafe` without a `// SAFETY:` comment.
- Never block the async runtime: SQLite runs on a dedicated thread or `spawn_blocking`.
- Stream or paginate. Never load an unbounded history or output.
- Every long operation and child process is cancellable. No orphan processes.
- Pass process arguments as a list, never through a shell string.
- Parameterize SQL values.
- Declare versions in `[workspace.dependencies]`. Disable unused default features.

## Rust performance

- Aim for the best performance: no needless clones or allocations on streaming paths.
- No memory leaks: every buffer and channel is bounded, every task and child process has an owner that ends it, no `Arc`/`Rc` cycles.

## Rust documentation

- `//!` doc on every crate and module: what it owns.
- `///` doc on every public item, with `# Errors` where it returns `Result`.
- Explain why, not what.
- `#![warn(missing_docs)]` in every library crate.

## Tests

- Rust only. No frontend tests.
- Test what breaks the app or loses data: driver event parsing, session lifecycle, permissions, git and worktree operations, migrations. No coverage target.
- SQLite tests use in-memory databases. Git tests use temporary repositories. Provider tests use fixtures, never the real CLI or account.

## Shutdown

- Quitting (Cmd+Q, closing the window, Ctrl+C or a signal in the terminal) exits completely, in development and production, on every OS.
- No background mode, tray or daemon.
- Every child process (agents, terminals) is terminated with its whole process tree on quit: process groups on macOS and Linux, `taskkill /T` on Windows.
- If sessions are working, ask for confirmation before quitting.

## Tauri

- Commands are thin: validate, call a crate, map the error.
- Commands are `async` and return serializable errors.
- Use channels for large or streamed data, not events.
- Least-privilege capabilities. Strict CSP. No remote content.
- Generate TypeScript types from Rust; never write them twice.
- Release profile: `lto = true`, `codegen-units = 1`, `strip = true`, `panic = "abort"`.

## TypeScript and React

- `strict` and `noUncheckedIndexedAccess`. No `any`.
- `bun run lint`, `bun run format:check` and `bun run typecheck` pass.
- Global state always uses Zustand. Navigation uses TanStack Router: what the user is looking at (the open session, the page) lives in the route, not in a store.
- Avoid re-renders: write only the code needed, subscribe to stores with narrow selectors, memoize with `useMemo` and `useCallback` what is passed down or used as a dependency, and keep every effect's dependency list exact. `make dev` runs react-scan to show them.
- Every delete or remove action asks for confirmation in a dialog. When it cannot be undone and loses work (a worktree with changes, a GitHub repository), the user also types the item's name.
- Keyboard shortcuts always use `@usehotkeys/react`.
- Forms use `react-hook-form` with a `zod` schema through `@hookform/resolvers`, built from the shadcn `field` components. The schema lives next to its form, in the feature's folder. Error messages are translation keys, never literal text. Mark a required field with `required` (or `aria-required`) on its control: the global CSS draws the red asterisk next to the label, so no form draws it by hand.
- Shared components and theme live in `packages/ui`.
- UI components come only from shadcn, installed by the user with `make ui-add c="<name>"`. Never write, copy or rewrite one by hand, and never hand-build a stand-in for one in the app: name the missing component and wait until it is installed.
- `invoke` only inside `packages/ipc`.
- No business logic in the UI.
- Virtualize every large list.
- Scroll natively (`overflow-auto` with `[scrollbar-gutter:stable]`), not with an overlay scrollbar such as `ScrollArea`: the system scrollbar floats on macOS and keeps its own width on Windows and Linux, so it never covers content.
- Lazy-load heavy views (terminal, diff). Justify each new dependency by its size.
- Keyboard-accessible.
- Two themes, light and dark, each tinted by the color the user chooses (`data-tint`). Style with theme tokens, never hardcoded colors.
- The UI is available in English and Spanish. No hardcoded user-facing strings.
- Everyday commands have a target in the `Makefile`; add one when you add a command.
- Fonts: Cascadia Code for headings and code, Manrope for everything else. Bundled, never remote.
- `apps/desktop/src` is organized by feature: code used by one feature lives in its folder under `features/`; only code shared by several features goes to `components/`, `hooks/` or `lib/`, imported as `#components/*`, `#hooks/*` and `#lib/*`.

## Security and privacy

- Kira stores no secrets: provider CLIs and `gh` manage their own. If one is ever needed, only in the OS credential store.
- Never write secrets to disk, logs, errors or history.
- No telemetry. Network traffic only from the user's tools (agent CLIs, `git`, `gh`), the update check and the speech model download the user asks for.
- Dictation audio is transcribed on the user's machine and never stored or sent.
- Never run a destructive git operation, or remove a worktree with uncommitted changes, without confirmation.

## Distribution

- GitHub Releases, created as drafts that the maintainer publishes. In-app updates with the Tauri updater.
- No Apple notarization or OS code signing.
