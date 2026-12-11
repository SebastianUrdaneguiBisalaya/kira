# Security Policy

## Reporting a vulnerability

**Do not open a public issue.** Report it privately through [GitHub security advisories](https://github.com/SebastianUrdaneguiBisalaya/kira/security/advisories/new).

Include:

- What an attacker could do
- Steps to reproduce it
- The Kira version and your operating system

You will get a reply as soon as possible. Please allow time for a fix before disclosing it.

## Supported versions

Kira is in beta. Only the latest release receives fixes.

## How Kira protects you

**Credentials.** Kira runs the agent CLI and `gh` you already have. It never reads, stores or forwards their credentials.

**Privacy.** No telemetry and no Kira account. Projects and history stay in a local database. Network traffic comes only from your tools (the agent CLI, `git`, `gh`), from update checks you start and from downloading the speech model if you ask for it. Dictation is transcribed on your computer; audio is never stored or sent.

**Your code.** Merging a pull request, deleting a repository or removing a worktree with uncommitted changes requires your confirmation.

**Agent permissions.** By default the agent asks before acting, and you see exactly what you approve.

**The app.** The interface loads no remote content, runs under a strict content security policy and can reach only the operations Kira defines.

**Updates.** An update is installed only if it is signed with Kira's key.

## What Kira does not protect against

- An agent acts with your user's permissions. Review what you approve, especially in auto-accept mode.
- Installers are not signed by Apple or Microsoft, so your system warns you. Download Kira only from [this repository's releases](https://github.com/SebastianUrdaneguiBisalaya/kira/releases).
