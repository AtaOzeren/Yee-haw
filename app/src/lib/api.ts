// Typed access to the Rust commands in src-tauri/src/commands.rs.

import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { ServiceName } from "./services";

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
  /** The email, or another short description, of the login in Claude Code or Codex. */
  signedInAs: string | null;
  hasDesktopData: boolean;
}

export type ServiceState =
  /** The service has never been used on this computer. */
  | { kind: "absent" }
  | { kind: "fresh"; signedInAs: string | null }
  | { kind: "legacyFound"; active: string | null; stored: string[]; signedInAs: string | null }
  | { kind: "ready"; accounts: Account[] }
  | { kind: "unreadable"; message: string; hasAccounts: boolean };

/** One tab per service. */
export type Board = Record<ServiceName, ServiceState>;

/** Whether to go ahead while Claude Code or Codex sessions are running. */
export type Sessions = "refuse" | "allow";

/** A page outside Yee-haw that the About page opens in the browser. */
export type Link = "repository" | "website" | "profile" | "coffee";

export interface ImportAnswers {
  activeName: string | null;
  claudeCodeOwner: string | null;
  sessions: Sessions;
}

/** One account: command names are unique within a service only. */
export interface AccountKey {
  service: ServiceName;
  command: string;
}

/** A new name and look for the account whose command name is `command`. */
export interface AccountEdit {
  service: ServiceName;
  command: string;
  name: string;
  icon: IconName;
  color: ColorName;
}

/** A chat of Claude Code or Codex on this computer. */
export interface Chat {
  id: string;
  title: string;
  /** The name of the folder it works in. */
  folder: string | null;
  /** Where that folder is: two can have the same name. */
  path: string | null;
  /** Milliseconds since 1970. */
  lastActive: number;
  /** Command names of the accounts whose desktop app lists it. */
  listedBy: string[];
}

export interface SwitchResult {
  account: string;
  relaunchError: string | null;
}

export type CommandError =
  | { kind: "sessionsRunning"; count: number }
  | { kind: "failed"; message: string };

export const api = {
  boardState: () => invoke<Board>("board_state"),
  initAccount: (service: ServiceName, name: string) =>
    invoke<void>("init_account", { account: { service, name } }),
  importSetup: (answers: ImportAnswers) => invoke<void>("import_setup", { answers }),
  switchAccount: ({ service, command }: AccountKey, sessions: Sessions) =>
    invoke<SwitchResult>("switch_account", { choice: { service, command, sessions } }),
  addAccount: (service: ServiceName, name: string) =>
    invoke<void>("add_account", { account: { service, name } }),
  editAccount: (edit: AccountEdit) => invoke<void>("edit_account", { edit }),
  removeAccount: ({ service, command }: AccountKey) =>
    invoke<void>("remove_account", { removal: { service, command } }),
  listChats: (service: ServiceName) => invoke<Chat[]>("list_chats", { service }),
  /** Switches to the account and opens the chat there. */
  sendChat: (chat: string, from: ServiceName, to: AccountKey, sessions: Sessions) =>
    invoke<SwitchResult>("send_chat", { parcel: { chat, from, ...to, sessions } }),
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
  | { kind: "sessionsRunning"; service: ServiceName; command: string; count: number }
  | { kind: "failed"; message: string }
  | { kind: "relaunchFailed"; service: ServiceName; account: string; error: string };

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
