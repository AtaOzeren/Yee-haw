# Yee-haw — Project Plan

A free, open-source, local app that switches the Claude desktop app and Claude Code
between accounts with one click (menu bar) or one command (terminal).
It grows out of the `claude-switch` zsh script, which already swaps the Claude
Desktop data folder on macOS.

## Decisions

| Topic | Decision |
|---|---|
| What gets switched | Claude Desktop **and** Claude Code, together |
| Platforms | macOS first, then Windows, then Linux (code is cross-platform from day one) |
| Main interface | An app window, plus a menu bar menu that lists the accounts; the same engine is also a CLI |
| Stack | Rust core + CLI, Tauri v2 tray app |
| Menu bar icon | One plain menu on either click: the accounts, Open Yee-haw, Quit Yee-haw |
| Theme | Full western, Claude-style orange |
| Accounts | Unlimited, named by the user; nothing hardcoded (see [Accounts](#accounts)) |
| MCP server logins (Claude Code) | Shared by all accounts; only the Claude login switches |
| Desktop MCP list (`claude_desktop_config.json`) | Per account; a new account starts with a copy of the current one |
| v1 extras | Add / rename / remove accounts, launch at login |
| Distribution | Unsigned at first: GitHub Releases; Homebrew and signing decided later |
| License | MIT |
| Legacy setup | Imported automatically on first run, no re-login |
| Claude Code running during a switch | Warn, let the user continue or cancel |
| UI language | English only |
| Commands | `yeehaw-claude-<account>` switches to that account; `yeehaw` manages accounts |

## Architecture

One Cargo workspace. The UI and the CLI are thin; every rule lives in `core`.

```
Yee-haw/
├── Cargo.toml                 workspace
├── Makefile                   make build | make test | make dev  (single-step build and test)
├── crates/
│   ├── core/                  yeehaw-core: no UI code
│   │   ├── accounts.rs        account registry (stable UUID + display name, color, avatar)
│   │   ├── switcher.rs        switch transaction with step journal and rollback
│   │   ├── targets/           trait SwitchTarget: stash / activate / rollback
│   │   │   ├── desktop.rs     Claude Desktop data folder
│   │   │   └── code.rs        Claude Code credentials + oauthAccount
│   │   ├── platform/          trait Platform: paths, quit/launch app, process detection, secret store
│   │   │   ├── macos.rs
│   │   │   ├── windows.rs     (phase 5)
│   │   │   └── linux.rs       (phase 6)
│   │   ├── lock.rs            one switch at a time (tray and CLI share it)
│   │   ├── commands.rs        creates / renames / removes yeehaw-claude-<account> links
│   │   └── legacy.rs          finds claude-switch folders by pattern; no names hardcoded
│   └── cli/                   clap: yeehaw switch | status | list | add | rename | remove,
│                              and yeehaw-claude-<account> dispatch
├── app/                       board window: Vite + TypeScript + Svelte 5 (standard Tauri layout)
│   └── src-tauri/             window, menu bar menu, launch at login, accounts.toml watcher;
│                              calls yeehaw-core directly
└── docs/
```

Why this shape:

- **Rust**: a ~2–5 MB CLI with no runtime, millisecond cold start, and the same
  code compiles for all three platforms.
- **Tauri v2**: uses the OS webview, so the app stays around 5–10 MB instead of
  Electron's 100+ MB, and a full western theme is plain HTML/CSS.
- **Svelte 5**: compiles away, so the board ships almost no framework runtime.
- **`SwitchTarget` and `Platform` traits**: Desktop and Code are two
  implementations of one interface, and each OS is one implementation of
  `Platform`. Adding Windows means adding a file, not editing `if` chains.
  Tests use in-memory fakes of both.

## Accounts

No account name is built in. `ata` and `ahmet` exist only in the old script;
one user may call their accounts `a` and `b`, another `Work` and `Side Project`.

- **Identity vs. name**: every account has a stable UUID and a display name the
  user picks. Folders and Keychain items are keyed by the UUID, so a rename only
  edits `accounts.toml`, and any name (spaces, Turkish letters, emoji) is safe
  on disk.
- **Name rules**: trimmed, 1–32 characters, unique ignoring case (`Work` and
  `work` cannot both exist).
- **Command name**: each account also has a command name used in
  `yeehaw-claude-<command name>`: lowercase ASCII letters, digits and hyphens,
  derived from the display name and editable (`ata` → `ata`,
  `Side Project` → `side-project`, `Ahmet Öz` → `ahmet-oz`). Unique, so no two
  accounts can share a command.
- **CLI matching**: `yeehaw switch` accepts the display name (case ignored,
  quoted if it has spaces) or the command name. `yeehaw switch` with no name
  goes back to the previous account, like `cd -`.
- **Which Claude login is behind a name**: each account shows the email Claude
  Code reports (`oauthAccount.emailAddress`), captured whenever the account is
  active. If a slot's email changes (someone logged into a different Claude
  account inside it), the board points it out.
- **First run, no old setup**: the account that is logged in now becomes the
  first account. The user names it; the Claude display name is offered as a
  suggestion.
- **Adding an account** creates an empty slot. The first switch to it opens
  Claude Desktop logged out and removes the Claude login from Claude Code's
  credential (after saving it to the previous account; MCP logins stay), so
  the user logs in once in each. Desktop's MCP list starts as a copy of the
  previous account's.
- **Removing an account** needs confirmation, is refused for the active
  account, and moves its data to the Trash instead of deleting it.
- **Legacy import** reads every `Claude.account-<name>` folder and the
  `.claude-switch-account` marker, and turns those names into display names.
  On this Mac that gives `ata` (active) and `ahmet`. If the marker is missing,
  the user is asked which name the logged-in account has; nothing is guessed.

## Terminal commands

```
yeehaw-claude-ata        switch Claude Desktop + Claude Code to "ata"
yeehaw-claude-ahmet      switch to "ahmet"
yeehaw list              accounts, their emails, which one is active
yeehaw add "Work"        new account (also creates yeehaw-claude-work)
yeehaw rename ata a      display name and command name; yeehaw-claude-ata becomes yeehaw-claude-a
yeehaw remove ahmet      removes the account and its command
yeehaw switch            back to the previous account
```

How the per-account commands work:

- There is one `yeehaw` binary. Each `yeehaw-claude-<account>` is a link to
  it in `~/.local/bin`; the binary reads the name it was started under and
  switches to that account. No shell config is edited, so it works in zsh,
  bash, fish and from scripts, and typing `yeehaw-claude-` + Tab lists the
  accounts.
- Adding, renaming or removing an account, from the menu bar or the terminal,
  updates the links in the same step.
- Yee-haw only creates a link where no file exists, and only deletes links
  that point to its own binary; it never overwrites someone else's command.
- `yeehaw doctor` reports and repairs missing or stale links;
  uninstalling removes all of them.
- On Windows, where links need extra rights, each command is a hard link to
  the binary (same mechanism, no admin rights).

## How a switch works

1. Take the lock (prevents the tray and CLI from switching at the same time).
2. Preflight: target account exists, stash folders are consistent, data folder
   is on the same volume as the stash folder. Detect running Claude Code
   processes; if any, return `NeedsConfirmation` so the UI or CLI can ask.
3. Quit Claude Desktop gracefully and wait until none of its processes are
   left, including the Claude Code copy it runs from its data folder. Yee-haw
   checks every 50 ms (Claude quits in about 0.66 s); the old script checked
   once a second.
4. **Desktop**: rename the active `Claude` folder into the current account's
   stash, then rename the target's stash into `Claude`. A rename on the same
   volume is atomic and instant regardless of folder size; nothing is copied.
5. **Code**: the Keychain item holds the Claude login (`claudeAiOauth`) next
   to MCP server logins (`mcpOAuth`). Save the current `claudeAiOauth` into the
   current account's secret, put the target's in its place, and leave every
   other key alone. Then replace `oauthAccount` in `~/.claude.json` with an
   atomic write (temp file + rename, every other key kept).
6. Record the active account atomically, relaunch Claude Desktop.
7. If any step fails, undo the completed steps in reverse order from the
   journal. Data is never deleted during a switch.

When the CLI runs inside a process tree that Claude Desktop owns (for example
the Code tab's terminal), quitting Claude would kill it halfway. The CLI
detects that and hands the switch to a detached process instead of refusing.

## Where data lives (macOS)

| Data | Location |
|---|---|
| Account registry, active account | `~/Library/Application Support/Yee-haw/accounts.toml` |
| Inactive Desktop data | `~/Library/Application Support/Yee-haw/accounts/<uuid>/desktop/` |
| Inactive Claude login (Claude Code) | Keychain item `Yee-haw login: <uuid>`, never written to disk |
| Inactive Claude Code profile (`oauthAccount`) | `~/Library/Application Support/Yee-haw/accounts/<uuid>/claude-code-account.json` |
| Active Desktop data | `~/Library/Application Support/Claude` (where Claude expects it) |
| Active Claude Code credential | Keychain item `Claude Code-credentials` (Claude Code's own; the name gets a hash suffix when `CLAUDE_CONFIG_DIR` is set) |

All Keychain access goes through `/usr/bin/security` with secrets passed on
stdin, the way Claude Code does it. Values over about 4 KB go as command
arguments instead, also as Claude Code does; only Claude Code's own item
reaches that size, once it holds several MCP logins. Details in
[phase-0-findings.md](phase-0-findings.md).

Claude Code chooses its Keychain item and settings file from
`CLAUDE_CONFIG_DIR`. Yee-haw records the pair it was set up with
(`Yee-haw/claude-code.toml`) and refuses to run against a different one, so a
shell or the menu bar app with other environment variables cannot file logins
under the wrong accounts.

On Windows and Linux, Claude Code keeps its credential in
`~/.claude/.credentials.json`; inactive ones go to Windows Credential Manager
or the Secret Service through the `keyring` crate.

## Performance budget

| Measure | Target |
|---|---|
| CLI cold start (`status`) | < 20 ms |
| Yee-haw's own work in a switch (excluding Claude quit/relaunch) | < 50 ms |
| Panel open after first open | < 100 ms |
| Idle CPU | 0 %: no polling; react to file-change and app launch/quit events |
| Idle memory (app) | < 40 MB; the window is hidden when closed, not rebuilt |
| Installer size | < 15 MB |

The switch is dominated by Claude Desktop shutting down and starting up, which
Yee-haw cannot speed up; the goal is to add nothing measurable on top.

## Design direction (full western)

- **Palette**: the frontier palette in [DESIGN.md](DESIGN.md): desert sand,
  worn leather, canyon rock and sunset, with Claude-style orange `#D97757` as
  the accent. No other colors.
- **Board**: the posters hang against a plain canyon-at-dusk gradient; textures
  are SVG filters, not image files.
- **Type**: Rye (woodtype) for headings, Bitter (slab serif) for text,
  Courier Prime (typewriter) for emails, commands and status lines. All OFL,
  bundled through npm (`@fontsource`), never fetched at runtime.
- **Accounts** as "Wanted" posters in two columns: name, Claude Code email, and
  one of Yee-haw's own icons (hat, boot, cactus, horseshoe, wagon wheel) in one
  of six colors, chosen per account. The active poster carries a "★ Ridin'"
  stamp.
- **Copy**: "Howdy, ata!", "Saddling up…", "Ridin' out as ahmet",
  "New rider in town" (add), "Run 'em out of town" (remove).
- **Motion**: when the app starts, the posters are hung up one after another
  and nailed; a tumbleweed rolls along the bottom while a request runs; a
  switch stamps the star onto the new poster in a puff of dust; the sunset in
  the corner breathes slowly. `prefers-reduced-motion` turns all of it off.
  No sound.
- **Corner scene**: a backlit cowboy against a desert sunset in the board's
  bottom-right corner, fading into the canyon.
- **Pop-ups**: every dialog is a torn poster (one shared component).
- **About**: its own page, printed as "The Yee-haw Gazette": the app, its
  maker and a coffee ad; every link opens in the browser.
- **Icons**: the cowboy hat is the brand mark: the app icon is a dark hat
  silhouette against a desert sunset, the menu bar shows the hat's
  silhouette. No Claude or Anthropic logo, and the README says the app is
  not affiliated with Anthropic.

## Roadmap

Each phase ends with something usable.

**Phase 0 — Groundwork and spikes**
- Install the Rust toolchain, create the workspace, Makefile, GitHub Actions
  (fmt, clippy, test).
- Prove the risky parts with throwaway code: Claude Code credential swap
  without Keychain prompts (likely via `/usr/bin/security`, which Claude Code
  itself uses), `~/.claude.json` patching, Desktop quit/relaunch timing.
- Done when: both swaps are proven by hand on this Mac.
- Status: done. Results in [phase-0-findings.md](phase-0-findings.md).

**Phase 1 — Core + CLI (macOS)**
- Registry with name rules, both targets, transaction and rollback, lock,
  legacy import, CLI commands and `yeehaw-claude-<account>` links,
  unit tests with fakes and integration tests in
  temp folders (including names with spaces, case clashes, Turkish letters).
- Done when: the CLI fully replaces `claude-switch`, now including Claude Code.
- Status: built and tested with fakes and temporary folders (`make check`);
  the first real switch on this Mac is run by hand from Terminal.app.

**Phase 2 — Tray app (macOS)**
- Tray icon (no Dock icon), panel window under the icon, account list with
  each account's email, first-run naming of the current account,
  switch with the "Claude Code is running" prompt, add/rename/remove,
  launch at login, live update when the CLI switches.
- Done when: daily use needs no terminal.
- Status: built (`make dev` runs it). The menu bar shows the active account's
  name and follows switches made in the terminal through a file watcher.
  Panel switches show progress, then the panel closes. `yeehaw-claude-*`
  commands point to the `yeehaw` next to the app when bundled, otherwise to
  `~/.local/bin/yeehaw`. The board can be designed in a plain browser with
  sample data: `npm --prefix app run dev`, then `http://localhost:1420/?state=ready`
  (or `fresh`, `legacy`, `sessions`, `failure`).
- Since then, Yee-haw opens as a regular app window: clicking it in Finder,
  Launchpad or the Dock shows the board. The Dock icon is there while the
  window is open; closing the window leaves Yee-haw in the menu bar, and only
  Quit ends it. Launched at login, it starts quietly in the menu bar.
- The menu bar panel was replaced by a plain menu (either click): every
  account with a tick on the active one, then "Open Yee-haw" and "Quit
  Yee-haw". Picking an account switches to it straight away, without opening
  the window; the window opens only when running Claude Code sessions need an
  answer or the switch fails. A switch from the board asks "Ride as …?" first.

**Phase 3 — Western theme**
- Design tokens, fonts, poster cards, animation, first-run
  "First ride" onboarding that runs the legacy import.
- Status: done. Icons and colors are stored per account in `accounts.toml`
  (older files get defaults); the About page carries the license and the
  maker's links.

**Phase 4 — macOS release**
- Universal build (Apple Silicon + Intel), GitHub Releases, README,
  Gatekeeper note for unsigned builds.
- Status: done. `make dist` builds the universal app with the `yeehaw` CLI
  inside, signed ad hoc, packed in a DMG. Pushing a `v*` tag runs
  `.github/workflows/release.yml`, which checks the tag against the app
  version, runs `make check` and `make dist`, and opens a draft release for
  the owner to publish. The README covers install, the first-launch
  Gatekeeper steps, the terminal commands and building from source. The MIT
  `LICENSE` file is added; Homebrew moved to Later.

**Phase 5 — Windows**
- `windows.rs`: `%APPDATA%\Claude`, process handling, Credential Manager,
  `.credentials.json`, hard-link account commands; MSI/NSIS installer from the
  Tauri bundler.

**Phase 6 — Linux**
- Claude Code switching (Desktop only where an unofficial build's paths are
  known), Secret Service, AppImage and .deb.

**Later**
- Homebrew tap (`AtaOzeren/homebrew-yeehaw`), code signing and
  notarization, auto-update, global hotkey, running two accounts side by side
  (experimental).

## Testing

- `make test` runs everything (`cargo test --workspace` plus UI tests).
- Core logic runs against fake `Platform` and secret-store implementations:
  no real Keychain, no real Claude.
- Rollback is tested by making each step fail in turn and checking the
  original state comes back intact.

## Risks

| Risk | Mitigation |
|---|---|
| Claude Desktop changes its data folder, bundle id or quit behavior | Paths in one place; detect the expected layout and refuse to switch if it looks different |
| Claude Code changes how it stores credentials | Same: verify the expected item and file shape before touching anything |
| Keychain permission prompts | Phase 0 spike decides the access method |
| An inactive account's token expires | That account logs in once again; nothing else is affected |
| Data loss | Rename only, never delete; journal + rollback; refuse when both active and stashed folders exist |
| Yee-haw is killed in the middle of a switch | The journal lives in memory, so nothing is undone automatically; the next switch refuses when folders are inconsistent. Later: a journal file checked at startup |
| A Claude Code session refreshes its token during a switch the user allowed with `--yes` | The refreshed token can be lost or saved under the old account; that is why running sessions need confirmation |
| Someone else's `yeehaw-claude-*` symlink points to a file named `yeehaw` | Yee-haw treats it as its own and may repoint or remove it |
