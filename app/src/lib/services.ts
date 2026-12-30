// The two services whose accounts hang on the board, and what each one calls its parts. The same
// names are in crates/core/src/service.rs.

import type { Board, ServiceState } from "./api";

export type ServiceName = "claude" | "chatgpt";

export const SERVICES: ServiceName[] = ["claude", "chatgpt"];

interface ServiceWords {
  /** What an account belongs to: "a Claude account". */
  name: string;
  /** The tab, which also names the command line tool where people know it better. */
  tab: string;
  desktopApp: string;
  cli: string;
}

const WORDS: Record<ServiceName, ServiceWords> = {
  claude: { name: "Claude", tab: "Claude", desktopApp: "Claude Desktop", cli: "Claude Code" },
  chatgpt: { name: "ChatGPT", tab: "ChatGPT · Codex", desktopApp: "ChatGPT", cli: "Codex" },
};

export function wordsOf(service: ServiceName): ServiceWords {
  return WORDS[service];
}

const TAB_KEY = "yeehaw-tab";

/** The tab that was open last time; it is only a convenience, so any trouble means the first. */
export function lastTab(storage: Pick<Storage, "getItem">): ServiceName {
  try {
    const saved = storage.getItem(TAB_KEY);
    return SERVICES.find((service) => service === saved) ?? "claude";
  } catch {
    return "claude";
  }
}

export function rememberTab(storage: Pick<Storage, "setItem">, service: ServiceName): void {
  try {
    storage.setItem(TAB_KEY, service);
  } catch {
    // The next start opens the first tab.
  }
}

/**
 * The services with a tab: the ones with accounts. Before the first account there is a tab for
 * every service that could be set up, so both can be chosen from.
 */
export function tabsOf(board: Board | null): ServiceName[] {
  if (!board) return [];
  const inUse = SERVICES.filter((service) => hasAccounts(board[service]));
  if (inUse.length > 0) return inUse;
  const present = SERVICES.filter((service) => board[service].kind !== "absent");
  return present.length > 0 ? present : SERVICES;
}

function hasAccounts(state: ServiceState): boolean {
  switch (state.kind) {
    case "ready":
    case "legacyFound":
      return true;
    case "unreadable":
      return state.hasAccounts;
    default:
      return false;
  }
}

/** What a new rider of a service means. */
export type Joining =
  /** Another account, logged in to after the first switch. */
  | { kind: "add" }
  /** The service's first account: the one that is logged in now gets a name. */
  | { kind: "name"; signedInAs: string | null }
  /** Nobody can join now. */
  | { kind: "closed"; reason: string };

export function joiningOf(state: ServiceState): Joining {
  switch (state.kind) {
    case "ready":
      return { kind: "add" };
    case "fresh":
      return { kind: "name", signedInAs: state.signedInAs };
    case "absent":
      return { kind: "closed", reason: "not on this computer" };
    case "legacyFound":
      return { kind: "closed", reason: "bring in its riders first" };
    case "unreadable":
      return { kind: "closed", reason: "in trouble" };
  }
}

/** The tab an arrow key, Home or End moves to; null for every other key. */
export function tabAfterKey(
  key: string,
  { tabs, selected }: { tabs: ServiceName[]; selected: ServiceName },
): ServiceName | null {
  const position = tabs.indexOf(selected);
  const count = tabs.length;
  switch (key) {
    case "ArrowRight":
      return tabs[(position + 1) % count] ?? null;
    case "ArrowLeft":
      return tabs[(position + count - 1) % count] ?? null;
    case "Home":
      return tabs[0] ?? null;
    case "End":
      return tabs[count - 1] ?? null;
    default:
      return null;
  }
}
