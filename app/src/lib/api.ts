// Typed access to the Rust commands in src-tauri/src/commands.rs.

import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export type IconName = "hat" | "boot" | "cactus" | "horseshoe" | "wagon-wheel";
export type ColorName = "orange" | "turquoise" | "brick" | "sage" | "denim" | "mustard";

export const ICONS: IconName[] = ["hat", "boot", "cactus", "horseshoe", "wagon-wheel"];
export const COLORS: ColorName[] = ["orange", "turquoise", "brick", "sage", "denim", "mustard"];

export interface Account {
  name: string;
  command: string;
  icon: IconName;
  color: ColorName;
  active: boolean;
  claudeCodeEmail: string | null;
  hasDesktopData: boolean;
}

export type BoardState =
  | { kind: "fresh"; claudeCodeEmail: string | null }
  | { kind: "legacyFound"; active: string | null; stored: string[]; claudeCodeEmail: string | null }
  | { kind: "ready"; accounts: Account[] };

/** Whether to go ahead while Claude Code sessions are running. */
export type Sessions = "refuse" | "allow";

/** A page outside Yee-haw that the About page opens in the browser. */
export type Link = "repository" | "website" | "profile" | "coffee";

export interface ImportAnswers {
  activeName: string | null;
  claudeCodeOwner: string | null;
  sessions: Sessions;
}

/** A new name and look for the account whose command name is `command`. */
export interface AccountEdit {
  command: string;
  name: string;
  icon: IconName;
  color: ColorName;
}

export interface SwitchResult {
  account: string;
  relaunchError: string | null;
}

export type CommandError =
  | { kind: "claudeCodeRunning"; count: number }
  | { kind: "failed"; message: string };

export const api = {
  boardState: () => invoke<BoardState>("board_state"),
  initAccount: (name: string) => invoke<void>("init_account", { name }),
  importSetup: (answers: ImportAnswers) => invoke<void>("import_setup", { answers }),
  switchAccount: (command: string, sessions: Sessions) =>
    invoke<SwitchResult>("switch_account", { choice: { command, sessions } }),
  addAccount: (name: string) => invoke<void>("add_account", { name }),
  editAccount: (edit: AccountEdit) => invoke<void>("edit_account", { edit }),
  removeAccount: (command: string) => invoke<void>("remove_account", { command }),
  openLink: (link: Link) => invoke<void>("open_link", { link }),
  quit: () => invoke<void>("quit"),
};

/** The window was shown, or accounts changed elsewhere (for example in the terminal). */
export async function onRefreshNeeded(callback: () => void): Promise<UnlistenFn> {
  const unlisteners = await Promise.all([
    listen("shown", callback),
    listen("accounts-changed", callback),
  ]);
  return () => unlisteners.forEach((unlisten) => unlisten());
}

/** A switch picked in the menu bar menu that needs an answer, or went wrong. */
export type RideTrouble =
  | { kind: "claudeCodeRunning"; command: string; count: number }
  | { kind: "failed"; message: string }
  | { kind: "relaunchFailed"; account: string; error: string };

/** The window opened because a switch picked in the menu bar menu ran into trouble. */
export function onRideTrouble(callback: (trouble: RideTrouble) => void): Promise<UnlistenFn> {
  return listen<RideTrouble>("ride-trouble", (event) => callback(event.payload));
}

export function asCommandError(error: unknown): CommandError {
  if (typeof error === "object" && error !== null && "kind" in error) {
    return error as CommandError;
  }
  return { kind: "failed", message: String(error) };
}
