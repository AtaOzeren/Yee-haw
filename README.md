# Yee-haw

Switch Claude Desktop and Claude Code between your accounts in one click.

![The Yee-haw board: a wanted poster for every account, a cowboy against the sunset](.github/images/board.png)

Yee-haw keeps several Claude accounts on one Mac. Pick an account's poster, or pick it in the
menu bar, and Claude Desktop restarts as that account while Claude Code switches with it. Every
account keeps its own login, chats, settings and Desktop MCP list, and everything stays on your
computer.

## Features

- As many accounts as you like, each with its own name, icon and color.
- One click on the board, or one pick in the menu bar, which always shows the active account.
- A warning before switching while Claude Code sessions are still running.
- A terminal command for every account: `yeehaw-claude-<account>`.
- Launch at login: Yee-haw waits quietly in the menu bar.
- An existing `claude-switch` setup is brought in on the first run, without logging in again.

## Install

1. Download `Yee-haw_<version>_universal.dmg` from the
   [latest release](https://github.com/AtaOzeren/Yee-haw/releases/latest). It runs on Macs with
   Apple Silicon and with Intel.
2. Open the DMG and drag **Yee-haw** into **Applications**.
3. Open Yee-haw and give the account you are logged in to now a name.

### First launch

Yee-haw is not signed with an Apple Developer ID yet, so macOS asks once before it opens:

1. Open Yee-haw. macOS says it cannot verify the app: click **Done**.
2. Open **System Settings → Privacy & Security**, scroll down to the message about Yee-haw and
   click **Open Anyway**.

Or clear the warning from Terminal:

```bash
xattr -dr com.apple.quarantine /Applications/Yee-haw.app
```

## Use

- **Switch**: click an account's poster and then **Ride**, or pick the account in the menu bar
  menu, which switches straight away.
- **Add an account**: click **New rider** at the bottom of the window, name it, switch to it and
  log in to Claude Desktop and Claude Code as usual.
- **Edit or remove**: hover over a poster and open its **⋯** menu.

### Terminal

Every account gets a command in `~/.local/bin`; add that folder to your `PATH` to use them:

```bash
yeehaw-claude-work
```

The `yeehaw` command manages the accounts. It comes inside the app; link it next to the account
commands to use it:

```bash
ln -s /Applications/Yee-haw.app/Contents/MacOS/yeehaw ~/.local/bin/yeehaw
```

| Command | What it does |
| --- | --- |
| `yeehaw list` | Show all accounts |
| `yeehaw status` | Print the active account |
| `yeehaw switch [account]` | Switch to an account, or back to the previous one |
| `yeehaw add <name>` | Add an account |
| `yeehaw rename <account> <new name>` | Rename an account and its command |
| `yeehaw remove <account>` | Remove an account; its Claude Desktop data goes to the Trash |
| `yeehaw doctor` | Check the setup and repair the account commands |

## Build from source

You need macOS with the Xcode Command Line Tools, [rustup](https://rustup.rs) and Node.js 22.
The Rust version is pinned in `rust-toolchain.toml` and installed on first use.

| Command | What it does |
| --- | --- |
| `make dev` | Run the app with live reload |
| `make check` | Lint and run every test |
| `make install` | Install the `yeehaw` command into `~/.local/bin` |
| `make dist` | Build the universal app and its DMG |

The window can also be designed in a plain browser with sample accounts:
`npm --prefix app run dev`, then open `http://localhost:1420/?state=ready`.

## Releasing

1. Set the new version in `Cargo.toml`, `app/package.json` and `app/src-tauri/tauri.conf.json`.
2. Either push a tag with that version, such as `v0.1.0`: GitHub Actions builds the DMG and
   opens a draft release; review it and press **Publish**.
3. Or publish a release on GitHub's Releases page with a new tag such as `v0.1.0`: GitHub
   Actions builds the DMG and adds it to that release within a few minutes.

## About

![The About page, printed as The Yee-haw Gazette](.github/images/about.png)

Made by Ata Özeren: [ataozeren.com](https://www.ataozeren.com/) ·
[GitHub](https://github.com/AtaOzeren) ·
[Buy me a coffee](https://buymeacoffee.com/ataozeren)

Released under the [MIT License](LICENSE).
