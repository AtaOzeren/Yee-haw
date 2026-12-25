# Yee-haw

Switch Claude Desktop and Claude Code between your accounts in one click.

![The Yee-haw board: a wanted poster for every account, a cowboy against the sunset](.github/images/board.png)

Yee-haw keeps several Claude accounts on one Mac or Windows computer. Pick an account's poster, or
pick it in the menu bar (the system tray on Windows), and Claude Desktop restarts as that account
while Claude Code switches with it. Every account keeps its own login, chats, settings and Desktop
MCP list, and everything stays on your computer.

## Features

- As many accounts as you like, each with its own name, icon and color.
- One click on the board, or one pick in the menu bar or system tray, which always shows the active
  account.
- A warning before switching while Claude Code sessions are still running.
- A terminal command for every account: `yeehaw-claude-<account>`.
- Launch at login: Yee-haw waits quietly in the menu bar or system tray.
- On a Mac, an existing `claude-switch` setup is brought in on the first run, without logging in
  again.

## Install

### macOS

1. Download `Yee-haw_<version>_universal.dmg` from the
   [latest release](https://github.com/AtaOzeren/Yee-haw/releases/latest). It runs on Macs with
   Apple Silicon and with Intel.
2. Open the DMG and drag **Yee-haw** into **Applications**.
3. Open Yee-haw and give the account you are logged in to now a name.

### Windows

1. Download `Yee-haw_<version>_x64-setup.exe` from the
   [latest release](https://github.com/AtaOzeren/Yee-haw/releases/latest). It needs 64-bit Windows
   and is tested on Windows 11.
2. Run it. It installs for your user only and needs no administrator rights.
3. Open Yee-haw from the Start menu and give the account you are logged in to now a name.

Claude Desktop has to be installed and opened once before.

### First launch

Yee-haw is not signed yet, so both systems ask once before it opens.

**macOS**

1. Open Yee-haw. macOS says it cannot verify the app: click **Done**.
2. Open **System Settings → Privacy & Security**, scroll down to the message about Yee-haw and
   click **Open Anyway**.

Or clear the warning from Terminal:

```bash
xattr -dr com.apple.quarantine /Applications/Yee-haw.app
```

**Windows**: if a blue window says "Windows protected your PC", click **More info** and then **Run
anyway**. Where Smart App Control is on, Windows blocks unsigned apps without that choice, and
Yee-haw cannot be installed yet.

## Use

- **Switch**: click an account's poster and then **Ride**, or pick the account in the menu bar
  or system tray menu, which switches straight away.
- **Add an account**: click **New rider** at the bottom of the window, name it, switch to it and
  log in to Claude Desktop and Claude Code as usual.
- **Edit or remove**: hover over a poster and open its **⋯** menu.

### Terminal

Every account gets a command in `~/.local/bin`, which is `%USERPROFILE%\.local\bin` on Windows. Add
that folder to your `PATH` to use them:

```bash
yeehaw-claude-work
```

The `yeehaw` command manages the accounts and comes with the app. On a Mac, link it next to the
account commands to use it:

```bash
ln -s /Applications/Yee-haw.app/Contents/MacOS/yeehaw ~/.local/bin/yeehaw
```

On Windows, add `%LOCALAPPDATA%\Yee-haw` to your `PATH` too. This opens the list of folders:

```powershell
rundll32 sysdm.cpl,EditEnvironmentVariables
```

Git Bash needs the account commands' full names, such as `yeehaw-claude-work.cmd`.

| Command | What it does |
| --- | --- |
| `yeehaw list` | Show all accounts |
| `yeehaw status` | Print the active account |
| `yeehaw switch [account]` | Switch to an account, or back to the previous one |
| `yeehaw add <name>` | Add an account |
| `yeehaw rename <account> <new name>` | Rename an account and its command |
| `yeehaw remove <account>` | Remove an account; its Claude Desktop data goes to the Trash or Recycle Bin |
| `yeehaw doctor` | Check the setup and repair the account commands |

## Where the accounts are kept

| | macOS | Windows |
| --- | --- | --- |
| Accounts and their Claude Desktop data | `~/Library/Application Support/Yee-haw` | `%USERPROFILE%\.yee-haw` |
| Claude Code logins of the other accounts | Keychain | Credential Manager |

Uninstalling Yee-haw leaves both in place, so installing it again brings every account back. To
let go of an account for good, remove it in Yee-haw first.

## Build from source

You need [rustup](https://rustup.rs) and Node.js 22, and on macOS the Xcode Command Line Tools or on
Windows the [Microsoft C++ Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/)
with "Desktop development with C++". The Rust version is pinned in `rust-toolchain.toml` and
installed on first use.

On macOS:

| Command | What it does |
| --- | --- |
| `make dev` | Run the app with live reload |
| `make check` | Lint and run every test |
| `make install` | Install the `yeehaw` command into `~/.local/bin` |
| `make dist` | Build the universal app and its DMG |

On Windows, `powershell -ExecutionPolicy Bypass -File scripts\windows.ps1 <job>` does the same:

| Job | What it does |
| --- | --- |
| `dev` | Run the app with live reload |
| `check` | Lint and run every test |
| `dist` | Build the app and its installer |

A pull request builds the Windows installer too, so a change made on a Mac can be tried on Windows:
download `windows-installer` from the **Artifacts** of its CI run.

The window can also be designed in a plain browser with sample accounts:
`npm --prefix app run dev`, then open `http://localhost:1420/?state=ready`.

## Releasing

1. Set the new version in `Cargo.toml`, `app/package.json` and `app/src-tauri/tauri.conf.json`.
2. Either push a tag with that version, such as `v0.2.0`: GitHub Actions builds the DMG and the
   Windows installer and opens a draft release with both; review it and press **Publish**.
3. Or publish a release on GitHub's Releases page with a new tag such as `v0.2.0`: GitHub
   Actions adds both files to that release once they are built.

## About

![The About page, printed as The Yee-haw Gazette](.github/images/about.png)

Made by Ata Özeren: [ataozeren.com](https://www.ataozeren.com/) ·
[GitHub](https://github.com/AtaOzeren) ·
[Buy me a coffee](https://buymeacoffee.com/ataozeren)

Released under the [MIT License](LICENSE).
