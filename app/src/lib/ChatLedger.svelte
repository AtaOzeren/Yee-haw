<script lang="ts">
  import { SvelteSet } from "svelte/reactivity";
  import type { Chat } from "./api";
  import AvatarIcon from "./AvatarIcon.svelte";
  import {
    ageOf,
    chatsOf,
    FIRST_CHATS,
    foldersOf,
    isFromTerminal,
    matching,
    type Folder,
    type Rider,
  } from "./express";
  import { tintOf, tornEdge } from "./looks";
  import { wordsOf } from "./services";

  // The chats of one account as lines of a ledger, under the folders they work in.
  interface Props {
    rider: Rider;
    /** All chats of the account's service; null while they are being read. */
    chats: Chat[] | null;
    /** Why the chats could not be read. */
    problem: string | null;
    now: number;
    chosenId: string | null;
    /** A chat was pressed, which may be the start of dragging it. */
    ongrab: (event: PointerEvent, chat: Chat) => void;
  }

  let { rider, chats, problem, now, chosenId = $bindable(), ongrab }: Props = $props();

  let search = $state("");
  /** The keys of folders that are closed, and of those that show all their chats. */
  const closedFolders = new SvelteSet<string>();
  const fullFolders = new SvelteSet<string>();

  const own = $derived(chatsOf(rider.account, chats ?? []));
  const isSearching = $derived(search.trim() !== "");
  const folders = $derived(foldersOf(matching(own, search)));

  // A chat nobody sees must not be sent by mistake.
  $effect(() => {
    if (chosenId === null || chats === null) return;
    const isSeen = folders.flatMap(visibleIn).some((chat) => chat.id === chosenId);
    if (!isSeen) chosenId = null;
  });

  /** A search shows all it finds, whatever was closed before. */
  function isOpen(folder: Folder): boolean {
    return isSearching || !closedFolders.has(folder.key);
  }

  function visibleIn(folder: Folder): Chat[] {
    if (!isOpen(folder)) return [];
    const hasChosenFurtherDown = folder.chats
      .slice(FIRST_CHATS)
      .some((chat) => chat.id === chosenId);
    const showsAll = isSearching || fullFolders.has(folder.key) || hasChosenFurtherDown;
    return showsAll ? folder.chats : folder.chats.slice(0, FIRST_CHATS);
  }

  function toggle(folder: Folder): void {
    if (!closedFolders.delete(folder.key)) closedFolders.add(folder.key);
  }
</script>

<section class="sheet" aria-labelledby="ledger-owner">
  <div class="paper torn-paper" style:clip-path={tornEdge("express-ledger")}>
    <header>
      <span class="icon" style:color={tintOf(rider.account.color)} aria-hidden="true">
        <AvatarIcon icon={rider.account.icon} size={32} />
      </span>
      <div class="owner">
        <h2 id="ledger-owner" class="display">{rider.account.name}</h2>
        <span class="typewriter detail"
          >{wordsOf(rider.service).tab}{rider.account.active ? " · ★ ridin'" : ""}</span
        >
      </div>
    </header>
    <input
      type="text"
      placeholder="Search by title or folder"
      aria-label="Search chats"
      bind:value={search}
    />
    {#if problem}
      <p class="typewriter empty" role="alert">{problem}</p>
    {:else if chats === null}
      <p class="typewriter empty">Opening the mailbag…</p>
    {:else if folders.length === 0}
      <p class="typewriter empty">
        {own.length === 0
          ? `${rider.account.name} has no ${wordsOf(rider.service).cli} chats yet.`
          : "No chat like that."}
      </p>
    {:else}
      <div class="list" role="radiogroup" aria-label="Chat to send">
        {#each folders as folder (folder.key)}
          {@const visible = visibleIn(folder)}
          {@const hidden = folder.chats.length - visible.length}
          <div class="folder" role="group" aria-label={folder.name}>
            <button
              type="button"
              class="folder-name"
              title={folder.key || undefined}
              aria-expanded={isOpen(folder)}
              disabled={isSearching}
              onclick={() => toggle(folder)}
            >
              <svg width="15" height="12" viewBox="0 0 15 12" aria-hidden="true">
                <path d="M1 2.2A1.2 1.2 0 0 1 2.2 1h3l1.5 1.7h6.1A1.2 1.2 0 0 1 14 3.9v5.9a1.2 1.2 0 0 1-1.2 1.2H2.2A1.2 1.2 0 0 1 1 9.8Z" />
              </svg>
              <span class="title">{folder.name}</span>
              <span class="typewriter detail">{folder.chats.length}</span>
              <span class="arrow" aria-hidden="true">›</span>
            </button>
            {#each visible as chat (chat.id)}
              <label class="letter" onpointerdown={(event) => ongrab(event, chat)}>
                <input type="radio" name="chat" value={chat.id} bind:group={chosenId} />
                <span class="title">{chat.title}</span>
                <span class="typewriter detail"
                  >{isFromTerminal(chat) ? "terminal · " : ""}{ageOf(chat.lastActive, now)}</span
                >
              </label>
            {/each}
            {#if hidden > 0 && isOpen(folder)}
              <button
                type="button"
                class="typewriter more"
                onclick={() => fullFolders.add(folder.key)}>Show {hidden} more</button
              >
            {/if}
          </div>
          {/each}
      </div>
    {/if}
  </div>
</section>

<style>
  /* The shadow is a filter, so it follows the torn edge. */
  .sheet {
    min-height: 0;
    filter: drop-shadow(0 4px 6px rgba(0, 0, 0, 0.55));
  }

  .paper {
    box-sizing: border-box;
    height: 100%;
    padding: 16px 16px 14px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  header {
    flex: none;
    display: flex;
    align-items: center;
    gap: 10px;
    padding-bottom: 7px;
    border-bottom: 3px double rgba(107, 62, 38, 0.55);
  }

  h2 {
    margin: 0;
    font-size: 19px;
    line-height: 1.15;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .owner {
    min-width: 0;
  }

  .icon {
    display: flex;
  }

  input[type="text"] {
    flex: none;
    box-sizing: border-box;
    width: 100%;
  }

  .list {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    scrollbar-color: var(--dune) transparent;
    scrollbar-width: thin;
  }

  .empty {
    margin: auto;
    text-align: center;
    color: var(--ink-faded);
    overflow-wrap: anywhere;
  }

  /* A line in the ledger, which can be picked or dragged; the chosen one is ringed in ink. */
  .letter {
    position: relative;
    display: flex;
    align-items: baseline;
    gap: 10px;
    padding: 7px 10px 7px 28px;
    border-bottom: 1px solid rgba(107, 62, 38, 0.25);
    cursor: grab;
  }

  .letter input {
    position: absolute;
    inset: 0;
    margin: 0;
    opacity: 0;
    cursor: inherit;
  }

  .letter:hover {
    background: rgba(107, 62, 38, 0.1);
  }

  .letter:has(input:checked) {
    background: rgba(107, 62, 38, 0.14);
    border-radius: 4px;
    box-shadow: inset 0 0 0 2px var(--orange-deep);
  }

  .letter:has(input:focus-visible) {
    outline: 2px solid var(--orange);
    outline-offset: -2px;
  }

  .letter .title {
    flex: 1;
    font-weight: 400;
  }

  .letter:has(input:checked) .title {
    font-weight: 700;
  }

  .letter .detail {
    flex: none;
  }

  .folder + .folder {
    margin-top: 8px;
  }

  .folder-name {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 7px;
    padding: 6px 10px 5px 6px;
    text-align: left;
    color: var(--brick);
    border-bottom: 1.5px solid rgba(107, 62, 38, 0.55);
  }

  .folder-name:disabled {
    opacity: 1;
  }

  .folder-name:hover:not(:disabled) {
    background: rgba(107, 62, 38, 0.1);
  }

  .folder-name svg {
    flex: none;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.4;
  }

  .arrow {
    margin-left: auto;
    font-size: 15px;
    line-height: 1;
    transition: transform 140ms ease;
  }

  .folder-name[aria-expanded="true"] .arrow {
    transform: rotate(90deg);
  }

  .more {
    padding: 6px 10px 6px 28px;
    font-size: 11px;
    color: var(--saddle);
  }

  .more:hover {
    color: var(--orange-deep);
  }

  .title {
    min-width: 0;
    font-weight: 700;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .detail {
    font-size: 11px;
    color: var(--ink-faded);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  @media (max-width: 640px) {
    .list {
      max-height: 250px;
    }

    .empty {
      margin: 24px auto;
    }
  }
</style>
