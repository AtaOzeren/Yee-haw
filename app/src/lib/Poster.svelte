<script lang="ts">
  import type { Account } from "./api";
  import AvatarIcon from "./AvatarIcon.svelte";
  import { focusOnMount } from "./focus";
  import { tiltOf, tintOf } from "./looks";

  interface Props {
    account: Account;
    /** Position on the board, for the staggered pin-up. */
    order: number;
    disabled: boolean;
    /** Just switched to: the star is stamped on and dust flies. */
    stamped: boolean;
    onswitch: (account: Account) => void;
    onrename: (account: Account, name: string) => void;
    onchangelook: (account: Account) => void;
    onremove: (account: Account) => void;
  }

  let { account, order, disabled, stamped, onswitch, onrename, onchangelook, onremove }: Props =
    $props();

  type Mode = "view" | "menu" | "renaming" | "confirmingRemoval";
  let mode = $state<Mode>("view");
  let newName = $state("");

  const detail = $derived(
    !account.active && !account.hasDesktopData
      ? "Log in on first ride"
      : (account.claudeCodeEmail ?? "Claude Code: not logged in"),
  );

  function startRenaming(): void {
    newName = account.name;
    mode = "renaming";
  }

  function submitRename(event: SubmitEvent): void {
    event.preventDefault();
    const name = newName.trim();
    mode = "view";
    if (name && name !== account.name) onrename(account, name);
  }

  /** Escape backs out of this poster's menu or form instead of closing the panel. */
  function backOutOnEscape(event: KeyboardEvent): void {
    if (event.key === "Escape" && mode !== "view") {
      event.stopPropagation();
      mode = "view";
    }
  }
</script>

<li
  class="poster parchment"
  class:active={account.active}
  class:stamped
  style:--tilt="{tiltOf(account.command)}deg"
  style:--order={order}
  style:--tint={tintOf(account.color)}
>
  <span class="nail" aria-hidden="true"></span>

  {#if mode === "renaming"}
    <form class="form" onsubmit={submitRename}>
      <span class="wanted display">Rename</span>
      <input
        type="text"
        aria-label="New name for {account.name}"
        maxlength="32"
        bind:value={newName}
        onkeydown={backOutOnEscape}
        use:focusOnMount
      />
      <div class="row">
        <button
          type="button"
          class="stamp-button quiet"
          onkeydown={backOutOnEscape}
          onclick={() => (mode = "view")}>Back</button
        >
        <button
          type="submit"
          class="stamp-button"
          disabled={!newName.trim()}
          onkeydown={backOutOnEscape}>Save</button
        >
      </div>
    </form>
  {:else if mode === "confirmingRemoval"}
    <div class="form">
      <span class="wanted display">Run 'em out?</span>
      <p><strong>{account.name}</strong> leaves town. Its data goes to the Trash.</p>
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
      <span class="portrait"><AvatarIcon icon={account.icon} size={38} /></span>
      <span class="name display">{account.name}</span>
      <span class="detail typewriter" title={detail}>{detail}</span>
      <span class="reward typewriter">{account.active ? " " : "Reward: one click"}</span>
    </button>
    {#if account.active}
      <span class="stamp display" aria-hidden="true">★ Ridin'</span>
    {/if}
    {#if stamped}
      <span class="dust" aria-hidden="true"><i></i><i></i><i></i><i></i><i></i></span>
    {/if}
    <button
      class="menu-button"
      aria-label="Options for {account.name}"
      aria-expanded={mode === "menu"}
      {disabled}
      onclick={() => (mode = mode === "menu" ? "view" : "menu")}>⋯</button
    >
    {#if mode === "menu"}
      <div class="menu" role="menu" tabindex="-1" onkeydown={backOutOnEscape}>
        <button role="menuitem" onclick={startRenaming}>Rename</button>
        <button
          role="menuitem"
          onclick={() => {
            mode = "view";
            onchangelook(account);
          }}>Change look</button
        >
        {#if !account.active}
          <button role="menuitem" onclick={() => (mode = "confirmingRemoval")}>Remove</button>
        {/if}
      </div>
    {/if}
  {/if}
</li>

<style>
  .poster {
    position: relative;
    height: 178px;
    transform: rotate(var(--tilt));
    transition:
      transform 160ms ease,
      box-shadow 160ms ease;
    animation: pin-up 420ms cubic-bezier(0.2, 0.9, 0.3, 1.25) backwards;
    animation-delay: calc(var(--order) * 55ms);
  }

  .poster:hover:not(.active) {
    transform: rotate(0deg) translateY(-3px);
    box-shadow:
      inset 0 0 14px rgba(107, 62, 38, 0.45),
      0 8px 14px rgba(0, 0, 0, 0.5);
  }

  .poster.active {
    box-shadow:
      inset 0 0 14px rgba(107, 62, 38, 0.45),
      0 0 0 2px var(--orange),
      0 4px 12px rgba(217, 119, 87, 0.35);
  }

  @keyframes pin-up {
    from {
      opacity: 0;
      transform: translateY(-14px) rotate(calc(var(--tilt) - 7deg));
    }
  }

  .nail {
    position: absolute;
    top: 5px;
    left: 50%;
    width: 7px;
    height: 7px;
    margin-left: -3.5px;
    border-radius: 50%;
    background: radial-gradient(circle at 35% 30%, #d9cbb4, #6d6153 60%, #3b3229);
    box-shadow: 0 1px 1px rgba(0, 0, 0, 0.6);
    z-index: 1;
  }

  .face {
    width: 100%;
    height: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    padding: 14px 10px 8px;
    box-sizing: border-box;
    color: var(--ink);
    text-align: center;
  }

  .face:disabled {
    opacity: 1;
  }

  .wanted {
    font-size: 14px;
    letter-spacing: 0.18em;
    color: var(--brick);
    text-transform: uppercase;
    border-bottom: 3px double rgba(107, 62, 38, 0.55);
    padding-bottom: 1px;
  }

  .portrait {
    margin: 7px 0 5px;
    width: 52px;
    height: 52px;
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
    font-size: 16px;
    line-height: 1.15;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .detail {
    max-width: 100%;
    margin-top: 3px;
    font-size: 10px;
    color: var(--ink-faded);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .reward {
    margin-top: auto;
    font-size: 9.5px;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--saddle);
    white-space: pre;
  }

  /* Sits where the reward line is on the other posters. */
  .stamp {
    position: absolute;
    bottom: 9px;
    left: 50%;
    padding: 1px 8px 0;
    font-size: 13px;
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
    top: 4px;
    right: 5px;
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
    top: 26px;
    right: 5px;
    z-index: 2;
    display: flex;
    flex-direction: column;
    min-width: 108px;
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

  .form {
    height: 100%;
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    justify-content: center;
    gap: 9px;
    padding: 14px 10px 10px;
    text-align: center;
  }

  .form p {
    margin: 0;
    font-size: 12px;
  }

  .form input {
    width: 100%;
    box-sizing: border-box;
    text-align: center;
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
