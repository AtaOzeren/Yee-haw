<script lang="ts">
  import AvatarIcon from "./AvatarIcon.svelte";
  import { canReceive, idOf, type Rider } from "./express";
  import { tiltOf, tintOf, tornEdge } from "./looks";
  import { wordsOf } from "./services";

  // An account a chat can be dropped on: a small poster next to the open ledger.
  interface Props {
    rider: Rider;
    /** A chat is picked, so the poster offers to take it. */
    takesChat: boolean;
    /** A chat is held over the poster. */
    hovered: boolean;
    disabled: boolean;
    onopen: () => void;
    ontake: () => void;
  }

  let { rider, takesChat, hovered, disabled, onopen, ontake }: Props = $props();

  const isKnown = $derived(canReceive(rider.account));
</script>

<li
  class="poster"
  class:hovered
  class:closed={!isKnown}
  data-receiver={isKnown ? idOf(rider) : undefined}
  style:--tilt="{tiltOf(idOf(rider)) * 0.8}deg"
>
  <div class="paper torn-paper" style:clip-path={tornEdge(idOf(rider))}>
    <span class="icon" style:color={tintOf(rider.account.color)} aria-hidden="true">
      <AvatarIcon icon={rider.account.icon} size={34} />
    </span>
    <span class="name display" title={rider.account.name}>{rider.account.name}</span>
    <span class="typewriter detail"
      >{wordsOf(rider.service).name}{rider.account.active ? " · ★ ridin'" : ""}</span
    >
    {#if !isKnown}
      <span class="typewriter detail action">Log in first</span>
    {:else if takesChat}
      <button
        class="stamp-button action"
        aria-label="Send to {rider.account.name}"
        {disabled}
        onclick={ontake}>Send here</button
      >
    {:else}
      <button
        class="stamp-button quiet action"
        aria-label="See the chats of {rider.account.name}"
        {disabled}
        onclick={onopen}>See chats</button
      >
    {/if}
  </div>
  <span class="nail" aria-hidden="true"></span>
</li>

<style>
  .poster {
    position: relative;
    transform: rotate(var(--tilt));
    filter: drop-shadow(0 3px 3px rgba(0, 0, 0, 0.55));
    transition:
      transform 160ms ease,
      filter 160ms ease;
  }

  /* Leans in for the chat that is held over it, lit by the sunset. */
  .hovered {
    transform: rotate(0deg) scale(1.06);
    filter: drop-shadow(0 0 2px var(--orange)) drop-shadow(0 0 9px var(--gold));
  }

  .paper {
    box-sizing: border-box;
    height: 100%;
    min-height: 158px;
    padding: 22px 10px 13px;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 2px;
    text-align: center;
  }

  /* So that a held chat is over the poster, not over its button. */
  .hovered .action {
    pointer-events: none;
  }

  .icon {
    display: flex;
    margin-bottom: 3px;
  }

  .name {
    max-width: 100%;
    font-size: 16px;
    line-height: 1.2;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .detail {
    font-size: 11px;
    color: var(--ink-faded);
  }

  .action {
    margin-top: auto;
  }

  .stamp-button {
    padding: 5px 10px;
    font-size: 10.5px;
  }

  .closed .icon,
  .closed .name {
    opacity: 0.55;
  }

  .nail {
    position: absolute;
    top: 7px;
    left: 50%;
    width: 9px;
    height: 9px;
    margin-left: -4.5px;
    border-radius: 50%;
    background: radial-gradient(circle at 35% 30%, #d9cbb4, #6d6153 60%, #3b3229);
    box-shadow: 0 1px 1px rgba(0, 0, 0, 0.6);
    pointer-events: none;
  }
</style>
