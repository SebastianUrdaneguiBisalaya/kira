# Releasing

## Signing key

Updates are only installed if they are signed with Kira's private key. This is
Tauri's own signature, not Apple notarization or OS code signing.

Create it once:

```sh
bun run --cwd apps/desktop tauri signer generate -w ~/.tauri/kira.key
```

- `~/.tauri/kira.key` is private. Never commit or share it. Back it up with its
  password: without them, installed copies can never be updated again.
- `~/.tauri/kira.key.pub` is public. Its content is `plugins.updater.pubkey` in
  `apps/desktop/src-tauri/tauri.conf.json`.

## GitHub secrets

The release build reads the key from two repository secrets:

```sh
gh secret set TAURI_SIGNING_PRIVATE_KEY < ~/.tauri/kira.key
gh secret set TAURI_SIGNING_PRIVATE_KEY_PASSWORD
```

## Building update files

`tauri.release.conf.json` turns on the signed update files. It is separate so
that a normal `make build` needs no key:

```sh
bun run build --config src-tauri/tauri.release.conf.json
```

It expects `TAURI_SIGNING_PRIVATE_KEY` and
`TAURI_SIGNING_PRIVATE_KEY_PASSWORD` in the environment.

## What the app downloads

The app reads `latest.json` from the latest published release. Drafts are
invisible to it, so nothing reaches users until the release is published.
