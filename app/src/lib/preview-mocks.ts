// Sample answers for the Rust commands, so the board can be designed in a plain browser:
// `npm run dev`, then open http://localhost:1420/?state=ready (or fresh, legacy, sessions, failure);
// add &window=main for the app window instead of the menu bar panel.
// Only loaded in development outside Tauri; production builds leave it out.

import { mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import type { Account, AccountEdit, PanelState } from "./api";

const SWITCH_DELAY_MS = 1200;

export function installPreviewMocks(query: URLSearchParams): void {
  let state = query.get("state");
  mockWindows(query.get("window") ?? "panel");
  let accounts: Account[] = [
    {
      name: "ata",
      command: "ata",
      icon: "hat",
      color: "orange",
      active: true,
      claudeCodeEmail: "ata@example.com",
      hasDesktopData: true,
    },
    {
      name: "ahmet",
      command: "ahmet",
      icon: "boot",
      color: "turquoise",
      active: false,
      claudeCodeEmail: "ahmet@example.com",
      hasDesktopData: true,
    },
    {
      name: "Side Project",
      command: "side-project",
      icon: "cactus",
      color: "brick",
      active: false,
      claudeCodeEmail: null,
      hasDesktopData: false,
    },
  ];
  let sessionsRunning = state === "sessions" ? 2 : 0;
  let autostart = false;

  const panelState = (): PanelState => {
    if (state === "fresh") return { kind: "fresh", claudeCodeEmail: "ata@example.com" };
    if (state === "legacy") {
      return {
        kind: "legacyFound",
        active: "ata",
        stored: ["ahmet"],
        claudeCodeEmail: "ahmet@example.com",
      };
    }
    return { kind: "ready", accounts };
  };
  const toCommand = (name: string) => name.toLowerCase().replace(/[^a-z0-9]+/g, "-");

  mockIPC(
    async (command, payload) => {
      const args = (payload ?? {}) as Record<string, unknown>;
      switch (command) {
        case "panel_state":
          return panelState();
        case "switch_account": {
          const choice = args.choice as { command: string; sessions: string };
          if (choice.sessions === "refuse" && sessionsRunning > 0) {
            throw { kind: "claudeCodeRunning", count: sessionsRunning };
          }
          if (state === "failure") {
            throw { kind: "failed", message: "switching failed (example); the previous account was restored" };
          }
          await new Promise((resolve) => setTimeout(resolve, SWITCH_DELAY_MS));
          sessionsRunning = 0;
          accounts = accounts.map((account) => ({
            ...account,
            active: account.command === choice.command,
          }));
          const active = accounts.find((account) => account.active);
          return { account: active?.name ?? "", relaunchError: null };
        }
        case "add_account": {
          const name = String(args.name);
          accounts = [
            ...accounts,
            {
              name,
              command: toCommand(name),
              icon: "horseshoe",
              color: "sage",
              active: false,
              claudeCodeEmail: null,
              hasDesktopData: false,
            },
          ];
          return null;
        }
        case "edit_account": {
          const edit = args.edit as AccountEdit;
          accounts = accounts.map((account) =>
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
        case "remove_account":
          accounts = accounts.filter((account) => account.command !== args.command);
          return null;
        case "init_account":
        case "import_setup":
          state = "ready";
          return null;
        case "plugin:app|version":
          return "0.1.0";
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
