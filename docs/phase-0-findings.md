# Phase 0 Findings

Checked on macOS 27.2, Claude Code 2.1.278, Claude Desktop with the Code tab.
No real login was changed: writes went to a throwaway Keychain item and to a
copy of `~/.claude.json`.

## Claude Code credential (Keychain)

- **Item**: service `Claude Code-credentials`, account = `$USER`.
  Claude Code falls back to the account `claude-code-user` when `$USER` has
  characters outside `[A-Za-z0-9._-]`.
- **Service name is not fixed**: when `CLAUDE_CONFIG_DIR` (or
  `CLAUDE_SECURESTORAGE_CONFIG_DIR`) is set, Claude Code appends
  `-<first 8 hex chars of sha256(config dir, NFC)>`. The config file then lives
  in that directory too. Yee-haw must compute both the same way.
- **Contents** (JSON):
  - `claudeAiOauth`: `accessToken`, `refreshToken`, `expiresAt`,
    `refreshTokenExpiresAt`, `scopes`, `subscriptionType`, `rateLimitTier`.
    This is the Claude login.
  - `mcpOAuth`: logins of MCP servers (one entry per server).
    These are not tied to the Claude account.
- **Access method**: Claude Code uses `/usr/bin/security`. Reading
  (`find-generic-password -w`) and writing (`security -i` reading
  `add-generic-password -U -a … -s … -X <hex>` from stdin) caused no permission
  prompt. Update (`-U`) and delete work the same way.
- **Gotcha**: `security … -w` prints the value as hex when it contains
  non-ASCII bytes. The reader must detect and decode that.
- **Gotcha**: a `security -i` input line longer than about 4 KB fails with
  exit status 1 *and still stores a corrupted value*. Claude Code sends
  longer values as arguments instead; Yee-haw does the same above 4032 bytes.
  (Found while building Phase 1.)
- **Config file**: Claude Code uses `<config dir>/.config.json` if it exists,
  otherwise `.claude.json` in `CLAUDE_CONFIG_DIR` or the home folder.
- **Item not found**: `security` exits with status 44 for find and delete.
- **Running sessions** cache the credential for 30 s and write it back when they
  refresh the token. That is why a switch warns about open Claude Code sessions.

Decisions that follow:

- Yee-haw talks to the Keychain only through `/usr/bin/security`, for the real
  item and for its own stash items. An unsigned Yee-haw binary changes identity
  with every build. Keychain access tied to it would ask again after every
  update. `/usr/bin/security` keeps one identity.
- Secrets go in through stdin, hex-encoded, never as command arguments (which
  other processes can read with `ps`).
- `refreshTokenExpiresAt` lets the panel warn "ahmet must log in again" before
  a switch, instead of failing after it.

## Claude Desktop

- The Code tab runs Desktop's own copy of Claude Code from
  `~/Library/Application Support/Claude/claude-code-fixed/` and gets its login
  from Desktop (environment variables and host token refresh), not from the
  Keychain. The folder swap covers it; the Keychain swap covers the terminal
  `claude`. Both targets are needed, as planned.
- Folder sizes here: active `Claude` 13 GB (303 MB of it is the bundled Claude
  Code), stashed `Claude.account-ahmet` 969 MB. Renaming is the only workable
  method; copying would take minutes. Each account carries its own bundled
  Claude Code, which the panel can show as disk usage.
- This session runs as a child of `/Applications/Claude.app`. Quitting Desktop
  from the Code tab's terminal kills the switch halfway. This confirms the
  detached handoff in the plan.
- **Quit time: 0.66 s** from the quit request until no Claude process is left
  (measured from Terminal.app, 50 ms checks; command below). The old script
  checks once a second, so it waited a full second here. Waiting for the
  process-exit event instead saves about 0.3–1 s per switch.

## `~/.claude.json`

- 238 KB here. With `serde_json` (`preserve_order`, `float_roundtrip`):
  parse + print 1.8 ms; replace `oauthAccount` + atomic write (temp file,
  `fsync`, rename) 8.2 ms.
- After the patch, key order is preserved and `oauthAccount` is the only
  changed key.
- The output is not byte-identical to the original. Claude Code escapes some
  non-ASCII characters (`—`, `·`, …); even
  `JSON.stringify(x, null, 2)` does not reproduce the file. The content is
  equal and Claude Code rewrites the file in its own style on its next write,
  so this is acceptable.
- **Concurrency is open**: Claude Code bundles `proper-lockfile`, but it could
  not be confirmed that it locks `~/.claude.json`. Phase 1: re-read the file
  immediately before writing, honor a `~/.claude.json.lock` if one exists, and
  confirm Claude Code's behavior by watching file activity while it runs.

## Desktop quit timing (run outside Claude)

Running this quits Claude Desktop, so it cannot run from the Code tab.
From Terminal.app (result here: `quit took 0.66s`):

```bash
s=$(perl -MTime::HiRes=time -e 'print time'); osascript -e 'quit app id "com.anthropic.claudefordesktop"'; for i in {1..600}; do pgrep -f /Applications/Claude.app/Contents/ >/dev/null || break; sleep 0.05; done; perl -MTime::HiRes=time -e "printf qq(quit took %.2fs\n), time-$s"; open -b com.anthropic.claudefordesktop
```

## Toolchain

- Rust 1.100.1 via rustup, pinned in `rust-toolchain.toml`.
- `make check` (fmt, clippy pedantic with `-D warnings`, tests) passes.
- CI runs `make check` on macOS and Ubuntu.
