<script lang="ts">
  import { onDestroy } from "svelte";
  import { api, asCommandError, type Account, type AccountKey, type Board, type Chat } from "./api";
  import BackButton from "./BackButton.svelte";
  import ChatLedger from "./ChatLedger.svelte";
  import { arrivalOf, idOf, noteOn, questionOn, ridersOf, type Rider } from "./express";
  import ReceiverPoster from "./ReceiverPoster.svelte";
  import type { ServiceName } from "./services";

  // The Pony Express office: one account's chats in an open ledger, and every other account as a
  // poster to drop a chat on.
  interface Props {
    board: Board;
    /** The account whose chats are shown. */
    sender: AccountKey | null;
    disabled: boolean;
    onsend: (from: ServiceName, chat: Chat, to: AccountKey, account: Account) => void;
    onclose: () => void;
  }

  let { board, sender = $bindable(), disabled, onsend, onclose }: Props = $props();

  /** How far the pointer moves before pressing a chat becomes dragging it. */
  const DRAG_START_PX = 6;
  /** A chat held this close to the edge of the posters scrolls them, this far at a time. */
  const SCROLL_EDGE_PX = 40;
  const SCROLL_STEP_PX = 7;
  const SCROLL_EVERY_MS = 16;

  let chats = $state<Partial<Record<ServiceName, Chat[]>>>({});
  let problem = $state<string | null>(null);
  let now = $state(Date.now());
  let chosenId = $state<string | null>(null);
  /** The id of the account the chosen chat was given to, until that is confirmed. */
  let receiverId = $state<string | null>(null);
  let dragged = $state<{ title: string; x: number; y: number } | null>(null);
  let hoveredId = $state<string | null>(null);
  let drag: AbortController | null = null;
  let posters = $state<HTMLUListElement>();

  const riders = $derived(ridersOf(board));
  const open = $derived(
    riders.find(
      ({ service, account }) => service === sender?.service && account.command === sender.command,
    ) ??
      riders.find(({ account }) => account.active) ??
      riders[0],
  );
  const service = $derived(open?.service);
  const others = $derived(riders.filter((rider) => rider !== open));
  const chosen = $derived(
    (service && chats[service]?.find((chat) => chat.id === chosenId)) || null,
  );
  const receiver = $derived(others.find((rider) => idOf(rider) === receiverId) ?? null);

  // Read again whenever the board is: the chats change along with the accounts.
  $effect(() => {
    void board;
    const wanted = service;
    if (!wanted) return;
    let outdated = false;
    api
      .listChats(wanted)
      .then((found) => {
        if (outdated) return;
        chats[wanted] = found;
        problem = null;
        now = Date.now();
      })
      .catch((error: unknown) => {
        if (outdated) return;
        const trouble = asCommandError(error);
        problem = trouble.kind === "failed" ? trouble.message : "The chats could not be read.";
      });
    return () => (outdated = true);
  });

  onDestroy(() => drag?.abort());

  function openLedger(rider: Rider): void {
    sender = { service: rider.service, command: rider.account.command };
    problem = null;
    letGo();
  }

  function letGo(): void {
    chosenId = null;
    receiverId = null;
  }

  /** Follows the pointer from the press on a chat until it is released. */
  function grab(event: PointerEvent, chat: Chat): void {
    if (disabled || event.button !== 0) return;
    drag?.abort();
    drag = new AbortController();
    const { signal } = drag;
    const { clientX: startX, clientY: startY } = event;
    const onmove = ({ clientX: x, clientY: y }: PointerEvent) => {
      if (!dragged) {
        if (Math.hypot(x - startX, y - startY) < DRAG_START_PX) return;
        chosenId = chat.id;
        receiverId = null;
      }
      dragged = { title: chat.title, x, y };
      hoveredId = receiverAt(x, y);
    };
    const ondrop = () => {
      if (dragged && hoveredId) receiverId = hoveredId;
      drag?.abort();
    };
    const scrolling = setInterval(scrollPosters, SCROLL_EVERY_MS);
    signal.addEventListener("abort", () => {
      clearInterval(scrolling);
      dragged = null;
      hoveredId = null;
    });
    window.addEventListener("pointermove", onmove, { signal });
    window.addEventListener("pointerup", ondrop, { signal });
    window.addEventListener("pointercancel", () => drag?.abort(), { signal });
    window.addEventListener("blur", () => drag?.abort(), { signal });
  }

  /** Brings posters further down within reach of a chat that is being held. */
  function scrollPosters(): void {
    if (!dragged || !posters) return;
    const { top, bottom, left } = posters.getBoundingClientRect();
    if (dragged.x < left) return;
    if (dragged.y > bottom - SCROLL_EDGE_PX) posters.scrollBy(0, SCROLL_STEP_PX);
    else if (dragged.y < top + SCROLL_EDGE_PX) posters.scrollBy(0, -SCROLL_STEP_PX);
    else return;
    hoveredId = receiverAt(dragged.x, dragged.y);
  }

  function receiverAt(x: number, y: number): string | null {
    const poster = document.elementFromPoint(x, y)?.closest<HTMLElement>("[data-receiver]");
    return poster?.dataset.receiver ?? null;
  }

  function send(): void {
    if (!open || !chosen || !receiver) return;
    const { service: to, account } = receiver;
    onsend(open.service, chosen, { service: to, command: account.command }, account);
  }
</script>

<div class="page" class:dragging={dragged}>
  <BackButton onclick={onclose} />
  <h1 class="display">Pony Express</h1>

  {#if open}
    <div class="columns">
      {#key idOf(open)}
        <ChatLedger
          rider={open}
          chats={chats[open.service] ?? null}
          {problem}
          {now}
          bind:chosenId
          ongrab={grab}
        />
      {/key}
      <ul aria-label="Other accounts" bind:this={posters}>
        {#each others as rider (idOf(rider))}
          <ReceiverPoster
            {rider}
            takesChat={chosen !== null}
            hovered={hoveredId === idOf(rider)}
            {disabled}
            onopen={() => openLedger(rider)}
            ontake={() => (receiverId = idOf(rider))}
          />
        {:else}
          <li class="alone typewriter">No one else in town. Add a new rider to send chats to.</li>
        {/each}
      </ul>
    </div>

    <div class="counter" aria-live="polite">
      {#if chosen && receiver}
        <p>
          <strong>{questionOn({ from: open, chat: chosen, to: receiver })}</strong>
          <span class="typewriter">
            {noteOn({ from: open, chat: chosen, to: receiver })}
            {arrivalOf(receiver.service, receiver.account)}
          </span>
        </p>
        <div class="answers">
          <button class="stamp-button quiet" onclick={letGo}>Not now</button>
          <button class="stamp-button" {disabled} onclick={send}>Send it</button>
        </div>
      {:else if others.length > 0}
        <p class="typewriter">
          {chosen
            ? "Drop it on a poster, or click Send here."
            : "Drag a chat onto the account that goes on with it."}
        </p>
      {/if}
    </div>
  {/if}

  {#if dragged}
    <span class="held torn-paper" style:left="{dragged.x}px" style:top="{dragged.y}px">
      {dragged.title}
    </span>
  {/if}
</div>

<style>
  .page {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 12px 24px calc(var(--card-lift) + 8px);
  }

  .dragging,
  .dragging :global(*) {
    cursor: grabbing !important;
  }

  h1 {
    margin: 0;
    text-align: center;
    font-size: 24px;
    line-height: 1.2;
    color: var(--gold);
  }

  .columns {
    flex: 1;
    min-height: 0;
    width: min(888px, 100%);
    margin: 0 auto;
    display: grid;
    grid-template-columns: minmax(0, 1.25fr) minmax(0, 1fr);
    gap: 10px;
  }

  /* However many accounts there are, only this side grows; the padding leaves room for a poster
     that leans in. */
  ul {
    list-style: none;
    min-height: 0;
    margin: 0;
    padding: 14px 16px;
    overflow: hidden auto;
    scrollbar-color: var(--saddle) transparent;
    scrollbar-width: thin;
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(132px, 1fr));
    align-content: start;
    gap: 16px 14px;
  }

  .alone {
    grid-column: 1 / -1;
    margin-top: 40px;
    text-align: center;
    color: var(--sand);
  }

  .counter {
    flex: none;
    box-sizing: border-box;
    width: min(888px, 100%);
    /* As high as the longest question, so that nothing moves when it is asked. */
    min-height: 92px;
    margin: 0 auto;
    padding: 9px 16px;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 16px;
    background:
      var(--grain),
      linear-gradient(to bottom, var(--leather-light), var(--leather));
    border-radius: 5px;
    box-shadow:
      inset 0 0 0 1px var(--saddle),
      0 2px 5px rgba(0, 0, 0, 0.4);
  }

  .counter p {
    margin: 0;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .counter strong {
    display: block;
    color: var(--gold);
  }

  .counter .typewriter {
    font-size: 11.5px;
    color: var(--sand);
  }

  .answers {
    flex: none;
    display: flex;
    gap: 8px;
  }

  .answers .quiet {
    color: var(--sand);
    box-shadow: inset 0 0 0 1.5px var(--saddle);
  }

  .answers .quiet:hover {
    background: var(--saddle);
  }

  /* The chat under the pointer, like a letter in the hand. */
  .held {
    position: fixed;
    z-index: 4;
    max-width: 230px;
    padding: 8px 14px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-weight: 700;
    border-radius: 2px;
    /* Beside the pointer, where it does not cover the name on a poster. */
    transform: translate(10px, 12px) rotate(-3deg);
    pointer-events: none;
  }

  /* A small window leaves the room to the chats: the strip grows only once it asks something. */
  @media (max-width: 640px), (max-height: 560px) {
    .counter {
      min-height: 0;
      padding-block: 7px;
    }
  }

  /* A narrow window hangs the posters under the ledger and scrolls as a whole. */
  @media (max-width: 640px) {
    .page {
      overflow-y: auto;
      padding: 36px 14px var(--card-lift);
      /* Nothing scrolls by in the gap that the counter leaves for the menu's open card. */
      mask-image: linear-gradient(
        to bottom,
        #000 calc(100% - var(--card-lift)),
        transparent calc(100% - var(--card-lift))
      );
    }

    .columns {
      flex: none;
      grid-template-columns: minmax(0, 1fr);
    }

    ul {
      overflow: visible;
    }

    /* Stays in sight while the posters scroll by. */
    .counter {
      position: sticky;
      bottom: 0;
      flex-wrap: wrap;
      margin-top: auto;
    }
  }
</style>
