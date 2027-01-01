// Sample answers for the Rust commands, so the board can be designed in a plain browser:
// `npm run dev`, then open http://localhost:1420/?state=ready (or fresh, legacy, sessions, failure,
// claude-only, chatgpt-only, absent, unreadable, crowd).
// Only loaded in development outside Tauri; production builds leave it out.

import { mockIPC } from "@tauri-apps/api/mocks";
import { version } from "../../package.json";
import type { Account, AccountEdit, AccountKey, Board, Chat, ServiceState } from "./api";
import type { ServiceName } from "./services";

const SWITCH_DELAY_MS = 1200;
const HOUR_MS = 3_600_000;

function sampleChats(titles: [string, string][], listedBy: string[][]): Chat[] {
  return titles.map(([title, folder], order) => ({
    id: `${folder}-${order}`,
    title,
    folder,
    path: `/work/${folder}`,
    lastActive: Date.now() - order * order * 5 * HOUR_MS,
    listedBy: listedBy[order % listedBy.length] ?? [],
  }));
}

const CHATS: Record<ServiceName, Chat[]> = {
  claude: sampleChats(
    [
      ["Fix the login bug", "Yee-haw"],
      ["Sayım stok bugını düzelt", "ayar_oto_b2b"],
      ["Tray icon on Linux", "Yee-haw"],
      ["A chat whose title is so long that it cannot possibly fit on one line of the list", "app"],
      ["Price table", "shop"],
      ["Release notes", "Yee-haw"],
      ["Dark mode", "shop"],
      ["Flaky test in CI", "app"],
      ["Onboarding copy", "shop"],
      ["Window buttons", "Yee-haw"],
      ["Poster edges", "Yee-haw"],
      ["Sunset colors", "Yee-haw"],
      ["Tumbleweed speed", "Yee-haw"],
      ["Icon on Windows", "Yee-haw"],
      ["Dust clouds", "Yee-haw"],
    ],
    [["ata"], ["ata", "ahmet"], [], ["ahmet"]],
  ),
  chatgpt: sampleChats(
    [
      ["Fix YouTube transcript click", "extension"],
      ["Review UI issues and plan fixes", "island"],
    ],
    [["ata", "work"]],
  ),
};

export function installPreviewMocks(initialState: string | null): void {
  let state = initialState;
  const accounts: Record<ServiceName, Account[]> = {
    claude: [
      {
        name: "ata",
        command: "ata",
        icon: "hat",
        color: "orange",
        active: true,
        signedInAs: "ata@example.com",
        hasDesktopData: true,
      },
      {
        name: "ahmet",
        command: "ahmet",
        icon: "boot",
        color: "turquoise",
        active: false,
        signedInAs: "ahmet@example.com",
        hasDesktopData: true,
      },
      {
        name: "Side Project",
        command: "side-project",
        icon: "cactus",
        color: "brick",
        active: false,
        signedInAs: null,
        hasDesktopData: false,
      },
    ],
    chatgpt: [
      {
        name: "ata",
        command: "ata",
        icon: "horseshoe",
        color: "denim",
        active: false,
        signedInAs: "ata@example.com",
        hasDesktopData: true,
      },
      {
        name: "Work",
        command: "work",
        icon: "wagon-wheel",
        color: "sage",
        active: true,
        signedInAs: "ata@work.example",
        hasDesktopData: true,
      },
    ],
  };
  if (state === "crowd") {
    for (const name of ["Work", "Client", "School"]) {
      accounts.claude.push({
        name,
        command: name.toLowerCase(),
        icon: "wagon-wheel",
        color: "mustard",
        active: false,
        signedInAs: null,
        hasDesktopData: true,
      });
    }
  }
  let sessionsRunning = state === "sessions" ? 2 : 0;
  let autostart = false;

  /** Services set up since the page was opened. */
  const named = new Set<ServiceName>();
  const stateOf = (service: ServiceName): ServiceState => {
    if (named.has(service)) return { kind: "ready", accounts: accounts[service] };
    switch (state) {
      case "fresh":
        return { kind: "fresh", signedInAs: "ata@example.com" };
      case "legacy":
        if (service === "chatgpt") return { kind: "fresh", signedInAs: null };
        return {
          kind: "legacyFound",
          active: "ata",
          stored: ["ahmet"],
          signedInAs: "ahmet@example.com",
        };
      case "claude-only":
        if (service === "chatgpt") return { kind: "fresh", signedInAs: "ata@example.com" };
        break;
      case "chatgpt-only":
        if (service === "claude") return { kind: "fresh", signedInAs: null };
        break;
      case "absent":
        if (service === "chatgpt") return { kind: "absent" };
        break;
      case "unreadable":
        if (service === "chatgpt") {
          return {
            kind: "unreadable",
            message: "config.toml: invalid key at line 3 (example)",
            hasAccounts: true,
          };
        }
        break;
    }
    return { kind: "ready", accounts: accounts[service] };
  };
  const board = (): Board => ({ claude: stateOf("claude"), chatgpt: stateOf("chatgpt") });
  const toCommand = (name: string) => name.toLowerCase().replace(/[^a-z0-9]+/g, "-");

  mockIPC(
    async (command, payload) => {
      const args = (payload ?? {}) as Record<string, unknown>;
      switch (command) {
        case "board_state":
          return board();
        case "switch_account": {
          const choice = args.choice as AccountKey & { sessions: string };
          if (choice.sessions === "refuse" && sessionsRunning > 0) {
            throw { kind: "sessionsRunning", count: sessionsRunning };
          }
          if (state === "failure") {
            throw { kind: "failed", message: "switching failed (example); the previous account was restored" };
          }
          await new Promise((resolve) => setTimeout(resolve, SWITCH_DELAY_MS));
          sessionsRunning = 0;
          accounts[choice.service] = accounts[choice.service].map((account) => ({
            ...account,
            active: account.command === choice.command,
          }));
          const active = accounts[choice.service].find((account) => account.active);
          return { account: active?.name ?? "", relaunchError: null };
        }
        case "list_chats":
          return CHATS[args.service as ServiceName];
        case "send_chat": {
          const parcel = args.parcel as AccountKey & { sessions: string };
          if (parcel.sessions === "refuse" && sessionsRunning > 0) {
            throw { kind: "sessionsRunning", count: sessionsRunning };
          }
          await new Promise((resolve) => setTimeout(resolve, SWITCH_DELAY_MS));
          if (state === "failure") {
            throw { kind: "failed", message: "ChatGPT did not take the chat (example)" };
          }
          sessionsRunning = 0;
          accounts[parcel.service] = accounts[parcel.service].map((account) => ({
            ...account,
            active: account.command === parcel.command,
          }));
          const active = accounts[parcel.service].find((account) => account.active);
          return { account: active?.name ?? "", relaunchError: null };
        }
        case "add_account": {
          const { service, name } = args.account as { service: ServiceName; name: string };
          accounts[service] = [
            ...accounts[service],
            {
              name,
              command: toCommand(name),
              icon: "horseshoe",
              color: "sage",
              active: false,
              signedInAs: null,
              hasDesktopData: false,
            },
          ];
          return null;
        }
        case "edit_account": {
          const edit = args.edit as AccountEdit;
          accounts[edit.service] = accounts[edit.service].map((account) =>
            account.command === edit.command
              ? {
                  ...account,
                  name: edit.name,
                  command: edit.name === account.name ? account.command : toCommand(edit.name),
                  icon: edit.icon,
                  color: edit.color,
                }
              : account,
          );
          return null;
        }
        case "remove_account": {
          const { service, command: removed } = args.removal as AccountKey;
          accounts[service] = accounts[service].filter((account) => account.command !== removed);
          return null;
        }
        case "init_account": {
          const { service, name } = args.account as { service: ServiceName; name: string };
          accounts[service] = accounts[service]
            .filter((account) => account.active)
            .map((account) => ({ ...account, name, command: toCommand(name) }));
          named.add(service);
          return null;
        }
        case "import_setup":
          state = "ready";
          return null;
        case "plugin:app|version":
          return version;
        case "plugin:autostart|is_enabled":
          return autostart;
        case "plugin:autostart|enable":
          autostart = true;
          return null;
        case "plugin:autostart|disable":
          autostart = false;
          return null;
        default:
          return null;
      }
    },
    { shouldMockEvents: true },
  );
}
