// What the Pony Express page shows: which chats, who can receive them, and what gets lost.

import type { Account, Board, Chat } from "./api";
import { SERVICES, wordsOf, type ServiceName } from "./services.ts";

/** An account and the service it is of. */
export interface Rider {
  service: ServiceName;
  account: Account;
}

/** Every account of every service that is set up. */
export function ridersOf(board: Board | null): Rider[] {
  return SERVICES.flatMap((service) => {
    const state = board?.[service];
    return state?.kind === "ready" ? state.accounts.map((account) => ({ service, account })) : [];
  });
}

/** Tells accounts apart, also those of different services with the same name. */
export function idOf({ service, account }: Rider): string {
  return `${service}/${account.command}`;
}

/**
 * The chats an account can send: the ones its desktop app lists. Chats of the terminal are in no
 * list, so every account has them.
 */
export function chatsOf(account: Account, chats: Chat[]): Chat[] {
  return chats.filter((chat) => isFromTerminal(chat) || chat.listedBy.includes(account.command));
}

export function isFromTerminal(chat: Chat): boolean {
  return chat.listedBy.length === 0;
}

/** The chats that work in one folder. */
export interface Folder {
  /** The folder's path, or nothing for chats without one. */
  key: string;
  name: string;
  chats: Chat[];
}

/** The chats by folder. Folders and chats keep their order, so the one used last comes first. */
export function foldersOf(chats: Chat[]): Folder[] {
  const folders = new Map<string, Folder>();
  for (const chat of chats) {
    const key = chat.path ?? "";
    const folder = folders.get(key) ?? { key, name: chat.folder ?? "No folder", chats: [] };
    folder.chats.push(chat);
    folders.set(key, folder);
  }
  return [...folders.values()];
}

/** How many chats of a folder are shown until more are asked for. */
export const FIRST_CHATS = 5;

/** The chats with every word of the search in their title or folder. */
export function matching(chats: Chat[], search: string): Chat[] {
  const words = simplified(search).split(/\s+/).filter(Boolean);
  return chats.filter((chat) => {
    const text = simplified(`${chat.title} ${chat.folder ?? ""}`);
    return words.every((word) => text.includes(word));
  });
}

/** Without case and accents, so that "sayim" finds "Sayım" too. */
function simplified(text: string): string {
  return text
    .toLowerCase()
    .normalize("NFD")
    .replace(/\p{Mark}/gu, "")
    .replace(/ı/g, "i");
}

const MINUTE_MS = 60_000;
const HOUR_MS = 60 * MINUTE_MS;
const DAY_MS = 24 * HOUR_MS;

/** How long ago, in the largest unit that fits; a clock that was set back counts as now. */
export function ageOf(time: number, now: number): string {
  const passed = now - time;
  if (passed < MINUTE_MS) return "just now";
  if (passed < HOUR_MS) return `${Math.floor(passed / MINUTE_MS)}m ago`;
  if (passed < DAY_MS) return `${Math.floor(passed / HOUR_MS)}h ago`;
  return `${Math.floor(passed / DAY_MS)}d ago`;
}

/** An account that never logged in would ask for that instead of opening a chat. */
export function canReceive(account: Account): boolean {
  return account.active || account.hasDesktopData || account.signedInAs !== null;
}

export interface Delivery {
  from: Rider;
  chat: Chat;
  to: Rider;
}

/** From whom to whom; the services are named where the accounts' names may not tell them apart. */
export function questionOn({ from, chat, to }: Delivery): string {
  const nameOf = ({ service, account }: Rider) =>
    from.service === to.service ? account.name : `${account.name} (${wordsOf(service).name})`;
  return `“${chat.title}” from ${nameOf(from)} to ${nameOf(to)}?`;
}

/** Claude accounts share the transcript, which goes some time after the chat is deleted in one. */
const SHARED_DELETION = "Deleting it in one account can delete it for both.";

/** Where the chat is afterwards, and what gets lost on the way. */
export function noteOn({ from, chat, to }: Delivery): string {
  const sender = from.account.name;
  const receiver = to.account.name;
  if (from.service === "chatgpt" && to.service === "chatgpt") {
    return "ChatGPT accounts share their Codex chats, so both have it and nothing is copied.";
  }
  if (to.service === "chatgpt") {
    return (
      "Claude keeps the original and ChatGPT gets a copy; each goes its own way. Long " +
      "outputs are cut, and images and Claude's thinking stay behind."
    );
  }
  if (from.service === "chatgpt") {
    return (
      "ChatGPT keeps the original and Claude gets a new copy; each goes its own way. " +
      "Images, Codex's thinking and parts of long chats stay behind."
    );
  }
  if (chat.listedBy.includes(to.account.command)) {
    return (
      `It is one chat that ${receiver} already has, so it just opens there. Nothing is moved. ` +
      SHARED_DELETION
    );
  }
  const keeper = isFromTerminal(chat) ? "The terminal" : sender;
  return (
    `${keeper} keeps it too: it is one chat, and both see what is written in it. ` +
    `${SHARED_DELETION} Claude's earlier thinking may stay behind, which can use more of the limit.`
  );
}

/** What sending does to the desktop app. */
export function arrivalOf(service: ServiceName, account: Account): string {
  const app = wordsOf(service).desktopApp;
  return account.active ? `${app} opens the chat.` : `${app} restarts as ${account.name}.`;
}
