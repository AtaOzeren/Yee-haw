<script lang="ts">
  import type { Account } from "./api";
  import AvatarIcon from "./AvatarIcon.svelte";
  import { tiltOf, tintOf, tornEdge } from "./looks";
  import { trashName } from "./platform";
  import { wordsOf, type ServiceName } from "./services";

  interface Props {
    service: ServiceName;
    account: Account;
    disabled: boolean;
    /** Just switched to: the star is stamped on and dust flies. */
    stamped: boolean;
    /** Place in the opening line-up when the app has just started; null afterwards. */
    entrance: number | null;
    onswitch: (account: Account) => void;
    onedit: (account: Account) => void;
    onremove: (account: Account) => void;
  }

  let { service, account, disabled, stamped, entrance, onswitch, onedit, onremove }: Props = $props();

  type Mode = "view" | "menu" | "confirmingRemoval";
  let mode = $state<Mode>("view");

  const detail = $derived(
    account.signedInAs ??
      (account.active || account.hasDesktopData
        ? `${wordsOf(service).cli}: not logged in`
        : "Log in on first ride"),
  );

  /** Escape backs out of this poster's menu or question instead of closing the panel. */
  function backOutOnEscape(event: KeyboardEvent): void {
    if (event.key === "Escape" && mode !== "view") {
      event.stopPropagation();
      mode = "view";
    }
  }
</script>

<li
  class="poster"
  class:active={account.active}
  class:stamped
  class:entering={entrance !== null}
  style:--entrance={entrance ?? 0}
  style:--tilt="{tiltOf(account.command)}deg"
  style:--tint={tintOf(account.color)}
>
  <div class="paper torn-paper" style:clip-path={tornEdge(account.command)}>
    {#if mode === "confirmingRemoval"}
      <div class="question">
        <span class="wanted display">Run 'em out?</span>
        <p><strong>{account.name}</strong> leaves town. Its data goes to the {trashName}.</p>
        <div class="row">
          <button
            class="stamp-button quiet"
            onkeydown={backOutOnEscape}
            onclick={() => (mode = "view")}>Back</button
          >
          <button
            class="stamp-button danger"
            {disabled}
            onkeydown={backOutOnEscape}
            onclick={() => {
              mode = "view";
              onremove(account);
            }}>Remove</button
          >
        </div>
      </div>
    {:else}
      <button
        class="face"
        disabled={disabled || account.active}
        aria-current={account.active ? "true" : undefined}
        title={account.active ? `${account.name} is in the saddle` : `Ride as ${account.name}`}
        onclick={() => onswitch(account)}
      >
        <span class="wanted display">Wanted</span>
        <span class="portrait"><AvatarIcon icon={account.icon} size={50} /></span>
        <span class="name display">{account.name}</span>
        <span class="detail typewriter" title={detail}>{detail}</span>
        <span class="reward typewriter">{account.active ? " " : "Reward: one click"}</span>
      </button>
      {#if account.active}
        <span class="stamp display" aria-hidden="true">★ Ridin'</span>
      {/if}
    {/if}
  </div>

  <span class="nail" aria-hidden="true"></span>
  {#if stamped}
    <span class="dust" aria-hidden="true"><i></i><i></i><i></i><i></i><i></i></span>
  {/if}

  {#if mode !== "confirmingRemoval"}
    <button
      class="menu-button"
      aria-label="Options for {account.name}"
      aria-expanded={mode === "menu"}
      {disabled}
      onkeydown={backOutOnEscape}
      onclick={() => (mode = mode === "menu" ? "view" : "menu")}>⋯</button
    >
  {/if}
  {#if mode === "menu"}
    <div class="menu" role="menu" tabindex="-1" onkeydown={backOutOnEscape}>
      <button
        role="menuitem"
        onclick={() => {
          mode = "view";
          onedit(account);
        }}>Edit</button
      >
      {#if !account.active}
        <button role="menuitem" onclick={() => (mode = "confirmingRemoval")}>Remove</button>
      {/if}
    </div>
  {/if}
</li>

<style>
  /* The poster's shadow is a filter, so it follows the torn edge instead of the box. */
  .poster {
    position: relative;
    height: 232px;
    transform: rotate(var(--tilt));
    filter: drop-shadow(0 3px 3px rgba(0, 0, 0, 0.55));
    transition:
      transform 160ms ease,
      filter 160ms ease;
  }

  .poster:hover:not(.active) {
    transform: rotate(0deg) translateY(-3px);
    filter: drop-shadow(0 8px 6px rgba(0, 0, 0, 0.55));
  }

  .poster.active {
    filter: drop-shadow(0 0 1px var(--orange)) drop-shadow(0 0 1.5px var(--orange))
      drop-shadow(0 4px 6px rgba(0, 0, 0, 0.5));
  }

  .paper {
    position: relative;
    height: 100%;
  }

  /* Opening line-up: each poster is hung up in turn and then nailed. Only transform and
     opacity change, so the motion stays smooth. */
  .poster.entering {
    animation: hang-up 780ms cubic-bezier(0.22, 1, 0.36, 1) backwards;
    animation-delay: calc(140ms + var(--entrance) * 120ms);
  }

  .entering .nail {
    animation: nail-in 360ms cubic-bezier(0.22, 1, 0.36, 1) backwards;
    animation-delay: calc(140ms + var(--entrance) * 120ms + 520ms);
  }

  @keyframes hang-up {
    from {
      opacity: 0;
      transform: translate3d(0, -34px, 0) rotate(calc(var(--tilt) - 5deg));
    }
    55% {
      opacity: 1;
    }
  }

  @keyframes nail-in {
    from {
      opacity: 0;
      transform: scale(1.9);
    }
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

  .face {
    width: 100%;
    height: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    padding: 20px 14px 12px;
    box-sizing: border-box;
    color: var(--ink);
    text-align: center;
  }

  .face:disabled {
    opacity: 1;
  }

  .wanted {
    font-size: 18px;
    letter-spacing: 0.18em;
    color: var(--brick);
    text-transform: uppercase;
    border-bottom: 3px double rgba(107, 62, 38, 0.55);
    padding-bottom: 1px;
  }

  .portrait {
    margin: 10px 0 7px;
    width: 70px;
    height: 70px;
    display: grid;
    place-items: center;
    color: var(--tint);
    background: rgba(107, 62, 38, 0.08);
    box-shadow:
      inset 0 0 0 1.5px rgba(107, 62, 38, 0.6),
      inset 0 0 0 4px rgba(244, 233, 216, 0.6),
      inset 0 0 0 5px rgba(107, 62, 38, 0.35);
  }

  .name {
    max-width: 100%;
    font-size: 21px;
    line-height: 1.15;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .detail {
    max-width: 100%;
    margin-top: 4px;
    font-size: 11.5px;
    color: var(--ink-faded);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .reward {
    margin-top: auto;
    font-size: 11px;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--saddle);
    white-space: pre;
  }

  /* Sits where the reward line is on the other posters. */
  .stamp {
    position: absolute;
    bottom: 12px;
    left: 50%;
    padding: 1px 10px 0;
    font-size: 16px;
    letter-spacing: 0.08em;
    white-space: nowrap;
    color: var(--orange-deep);
    border: 2px solid var(--orange-deep);
    border-radius: 3px;
    transform: translateX(-50%) rotate(-7deg);
    opacity: 0.88;
    mix-blend-mode: multiply;
    pointer-events: none;
  }

  .stamped .stamp {
    animation: stamp-down 380ms cubic-bezier(0.3, 1.5, 0.5, 1) both;
  }

  @keyframes stamp-down {
    from {
      opacity: 0;
      transform: translateX(-50%) rotate(-25deg) scale(2.4);
    }
  }

  .dust {
    position: absolute;
    left: 0;
    right: 0;
    bottom: -6px;
    height: 0;
    pointer-events: none;
  }

  .dust i {
    position: absolute;
    bottom: 0;
    width: 18px;
    height: 18px;
    border-radius: 50%;
    background: radial-gradient(circle, rgba(227, 207, 168, 0.85), rgba(227, 207, 168, 0));
    animation: puff 650ms ease-out forwards;
  }

  .dust i:nth-child(1) {
    left: 6%;
    --drift: -14px;
  }
  .dust i:nth-child(2) {
    left: 26%;
    --drift: -6px;
    animation-delay: 40ms;
  }
  .dust i:nth-child(3) {
    left: 45%;
    --drift: 0px;
    animation-delay: 80ms;
  }
  .dust i:nth-child(4) {
    left: 64%;
    --drift: 7px;
    animation-delay: 40ms;
  }
  .dust i:nth-child(5) {
    left: 82%;
    --drift: 15px;
  }

  @keyframes puff {
    from {
      opacity: 0.9;
      transform: translate(0, 0) scale(0.4);
    }
    to {
      opacity: 0;
      transform: translate(var(--drift), -26px) scale(2.2);
    }
  }

  .menu-button {
    position: absolute;
    top: 9px;
    right: 10px;
    width: 22px;
    height: 20px;
    border-radius: 3px;
    color: var(--ink-faded);
    font-size: 15px;
    line-height: 1;
    opacity: 0;
    transition: opacity 120ms ease;
  }

  .poster:hover .menu-button,
  .menu-button:focus-visible,
  .menu-button[aria-expanded="true"] {
    opacity: 1;
  }

  .menu-button:hover:not(:disabled) {
    background: rgba(107, 62, 38, 0.15);
    color: var(--ink);
  }

  .menu {
    position: absolute;
    top: 31px;
    right: 10px;
    z-index: 2;
    display: flex;
    flex-direction: column;
    min-width: 96px;
    padding: 4px;
    border-radius: 4px;
    background: var(--leather);
    box-shadow: 0 6px 16px rgba(0, 0, 0, 0.55);
  }

  .menu button {
    padding: 5px 8px;
    text-align: left;
    border-radius: 3px;
    color: var(--parchment);
    font-size: 12px;
  }

  .menu button:hover {
    background: var(--saddle);
  }

  .question {
    height: 100%;
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    justify-content: center;
    gap: 9px;
    padding: 14px 11px 10px;
    text-align: center;
  }

  .question p {
    margin: 0;
    font-size: 13px;
  }

  .row {
    display: flex;
    justify-content: center;
    gap: 6px;
  }

  .row .stamp-button {
    padding: 5px 9px;
    font-size: 11px;
  }
</style>
