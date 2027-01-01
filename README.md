# Yee-haw

Switch Claude and ChatGPT between your accounts in one click.

![The Yee-haw board: a wanted poster for every account, the last light on the horizon and a menu of playing cards](.github/images/board.png)

Yee-haw keeps several Claude and ChatGPT accounts on one Mac, Windows or Linux computer. Pick an
account's poster, or pick it in the menu bar (the system tray on Windows and Linux), and the
desktop app restarts as that account while its command line tool switches with it: Claude Desktop
with Claude Code, ChatGPT with Codex. Everything stays on your computer.

## Features

- As many accounts as you like, each with its own name, icon and color.
- Claude and ChatGPT side by side: each has its own accounts, and switching one never touches the
  other.
- One click on the board, or one pick in the menu bar or system tray.
- A warning before switching while Claude Code or Codex sessions are still running.
- A terminal command for every account: `yeehaw-claude-<account>` and `yeehaw-chatgpt-<account>`.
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

On Windows, Claude Desktop has to be installed and opened once before its accounts can be set up.

### Linux

1. Download the package for your computer from the
   [latest release](https://github.com/AtaOzeren/Yee-haw/releases/latest): `amd64` for Intel and
   AMD processors, `arm64` or `aarch64` for ARM. It is tested on Ubuntu 24.04 and needs at least
   Ubuntu 22.04 or Debian 12.
2. On Ubuntu and Debian, install the `.deb`:

   ```bash
   sudo apt install ./Yee-haw_*.deb
   ```

   Elsewhere, make the `.AppImage` executable and open it.
3. Open Yee-haw from the applications menu and give the account you are logged in to now a name.

The logins of the other accounts are kept in GNOME Keyring or KWallet, so one of them has to be
installed and unlocked. On GNOME outside Ubuntu, the tray icon needs the
[AppIndicator extension](https://extensions.gnome.org/extension/615/appindicator-support/); without
it, open Yee-haw again to bring its window back.

### First launch

Yee-haw is not signed yet, so macOS and Windows ask once before it opens.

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

- **Claude or ChatGPT**: a tab at the top for each one you have accounts of. The first time,
  Yee-haw asks for a name for the account that is logged in now.
- **Switch**: click an account's poster and then **Ride**, or pick the account in the menu bar
  or system tray menu, which switches straight away.
- **Add an account**: click **New rider** at the bottom of the window, choose Claude or ChatGPT,
  name it, switch to it and log in as usual. The first account of a service is the one that is
  logged in now, and brings its tab.
- **Edit or remove**: hover over a poster and open its **⋯** menu.

Do not log out of an account to change to another one: logging out ends that login for good, and
Yee-haw could only bring back a login that no longer works.

### What belongs to an account

| | Switches with the account | Shared by all accounts |
| --- | --- | --- |
| Claude Desktop | Everything: login, chats, settings, MCP list | |
| Claude Code | The login | Settings, sessions, MCP servers and their logins |
| ChatGPT app | The login, and with it the chats; window data and cookies | |
| Codex | The login | `~/.codex`: settings, `AGENTS.md`, skills, MCP servers, local threads |

Yee-haw switches Codex logins that are kept in `auth.json`, which is what Codex does by default. If
`cli_auth_credentials_store` in `~/.codex/config.toml` says otherwise, it tells you so and changes
nothing.

### Terminal

Every account gets a command in `~/.local/bin`, which is `%USERPROFILE%\.local\bin` on Windows. Add
that folder to your `PATH` to use them:

```bash
yeehaw-claude-work
```

```bash
yeehaw-chatgpt-work
```

The `yeehaw` command manages the accounts and comes with the app. The `.deb` puts it on your `PATH`
by itself, and the AppImage puts it in `~/.local/share/yee-haw/bin`. On a Mac, link it next to the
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
| `yeehaw list` | Show all accounts of both services |
| `yeehaw status` | Print the active account |
| `yeehaw switch [account]` | Switch to an account, or back to the previous one |
| `yeehaw add <name>` | Add an account |
| `yeehaw rename <account> <new name>` | Rename an account and its command |
| `yeehaw remove <account>` | Remove an account; its desktop app data goes to the Trash or Recycle Bin |
| `yeehaw chats` | Show the Claude Code chats on this computer, or with `--service chatgpt` those of Codex; `--all` shows more than the latest 20 |
| `yeehaw send <chat> <account>` | Switch to an account and continue a chat there (macOS) |
| `yeehaw doctor` | Check the setup and repair the account commands |

These mean Claude accounts. Add `--service chatgpt` for ChatGPT accounts:

```bash
yeehaw add Work --service chatgpt
```

### Continue a chat with another account

On a Mac, a chat can come along to another account. Click **Pony Express** at the bottom of the window
and drag the chat onto the poster of the account that goes on with it. **See chats** on a poster opens
the chats of that account, without switching to it.

In the terminal, `yeehaw chats` shows the chats of Claude Code with the accounts that list them. Name
one by its title or the start of its id:

```bash
yeehaw send "Fix the login" work
```

Claude Desktop restarts as that account and opens the chat. It stays one chat: both accounts list
it and continue the same conversation. Deleting it in one account can delete it for
both, so archive it instead. Claude's earlier thinking belongs to the account it was
written with, so the first replies can be slower and use more of the new account's limit. Log in to
Claude Desktop with an account once before sending it a chat.

With `--service chatgpt` the chat goes to a ChatGPT account and continues in Codex:

```bash
yeehaw send "Fix the login" work --service chatgpt
```

ChatGPT gets a copy, and sending the chat again adds its new messages to that copy. Long outputs are
cut, and images and Claude's thinking stay behind. A chat deleted in ChatGPT cannot be sent there
again.

ChatGPT shows the chat under the project of its folder. Without such a project it is under
**Recents**, until you add the folder as a project.

A chat of Codex goes the other way. `yeehaw chats --service chatgpt` shows them, and a Claude account
is where a chat goes without the option:

```bash
yeehaw send "Fix the login" work
```

Claude gets a new copy every time. Images, thinking and the middle of long outputs stay behind, and a
very long chat loses its oldest part. When a chat of Claude Code has the same title, that one is sent;
use the id for the one of Codex. ChatGPT accounts
share the chats of Codex, so between them only the account changes.

## Where the accounts are kept

| | macOS | Windows | Linux |
| --- | --- | --- | --- |
| Accounts and their desktop app data | `~/Library/Application Support/Yee-haw` | `%USERPROFILE%\.yee-haw` | `~/.local/share/yee-haw` |
| Command line logins of the other accounts | Keychain | Credential Manager | GNOME Keyring or KWallet |

Uninstalling Yee-haw leaves both in place, so installing it again brings every account back. To
let go of an account for good, remove it in Yee-haw first.

## Build from source

You need [rustup](https://rustup.rs) and Node.js 22, and:

- on macOS, the Xcode Command Line Tools;
- on Windows, the
  [Microsoft C++ Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) with
  "Desktop development with C++";
- on Ubuntu and Debian, the packages that `scripts/linux-packages.sh` installs.

The Rust version is pinned in `rust-toolchain.toml` and installed on first use.

On macOS and Linux:

| Command | What it does |
| --- | --- |
| `make dev` | Run the app with live reload |
| `make check` | Lint and run every test |
| `make install` | Install the `yeehaw` command into `~/.local/bin` |
| `make dist` | Build the universal app and its DMG, or the `.deb` and the AppImage |

On Windows, `powershell -ExecutionPolicy Bypass -File scripts\windows.ps1 <job>` does the same:

| Job | What it does |
| --- | --- |
| `dev` | Run the app with live reload |
| `check` | Lint and run every test |
| `dist` | Build the app and its installer |

A pull request builds the Windows installer and the Linux packages too, so a change made on a Mac
can be tried there: download `windows-installer`, `linux-x64` or `linux-arm64` from the
**Artifacts** of its CI run.

The window can also be designed in a plain browser with sample accounts:
`npm --prefix app run dev`, then open `http://localhost:1420/?state=ready`.

## Releasing

1. Set the new version in `Cargo.toml`, `app/package.json` and `app/src-tauri/tauri.conf.json`.
2. Either push a tag with that version, such as `v0.4.0`: GitHub Actions builds the DMG, the
   Windows installer and the Linux packages and opens a draft release with all of them; review it
   and press **Publish**.
3. Or publish a release on GitHub's Releases page with a new tag such as `v0.4.0`: GitHub
   Actions adds the files to that release once they are built.

## About

![The About page, printed as The Yee-haw Gazette](.github/images/about.png)

Made by Ata Özeren: [ataozeren.com](https://www.ataozeren.com/) ·
[GitHub](https://github.com/AtaOzeren) ·
[Buy me a coffee](https://buymeacoffee.com/ataozeren)

Yee-haw is not affiliated with Anthropic or OpenAI. Released under the [MIT License](LICENSE).
