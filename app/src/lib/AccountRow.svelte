<script lang="ts">
  import type { Account } from "./api";
  import { focusOnMount } from "./focus";

  interface Props {
    account: Account;
    disabled: boolean;
    onswitch: (account: Account) => void;
    onrename: (account: Account, name: string) => void;
    onremove: (account: Account) => void;
  }

  let { account, disabled, onswitch, onrename, onremove }: Props = $props();

  type Mode = "view" | "renaming" | "confirmingRemoval";
  let mode = $state<Mode>("view");
  let newName = $state("");

  const detail = $derived.by(() => {
    if (!account.active && !account.hasDesktopData) return "Log in after the first switch";
    return `Claude Code: ${account.claudeCodeEmail ?? "not logged in"}`;
  });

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

  function cancelOnEscape(event: KeyboardEvent): void {
    if (event.key === "Escape") {
      // Escape closes the rename box, not the whole panel.
      event.stopPropagation();
      mode = "view";
    }
  }
</script>

<li class:active={account.active}>
  {#if mode === "renaming"}
    <form class="rename" onsubmit={submitRename}>
      <input
        type="text"
        aria-label="New name for {account.name}"
        maxlength="32"
        bind:value={newName}
        onkeydown={cancelOnEscape}
        use:focusOnMount
      />
      <button type="submit" class="primary" disabled={!newName.trim()}>Save</button>
    </form>
  {:else if mode === "confirmingRemoval"}
    <div class="confirm">
      <span>Run <strong>{account.name}</strong> out of town? Its data goes to the Trash.</span>
      <div class="buttons">
        <button class="secondary" onclick={() => (mode = "view")}>Cancel</button>
        <button
          class="primary danger"
          {disabled}
          onclick={() => {
            mode = "view";
            onremove(account);
          }}>Remove</button
        >
      </div>
    </div>
  {:else}
    <button
      class="switch"
      disabled={disabled || account.active}
      aria-current={account.active ? "true" : undefined}
      title={account.active ? "In use" : `Switch to ${account.name}`}
      onclick={() => onswitch(account)}
    >
      <span class="star" aria-hidden="true">{account.active ? "★" : "☆"}</span>
      <span class="text">
        <span class="name">{account.name}</span>
        <span class="detail muted">{detail}</span>
      </span>
    </button>
    <div class="tools">
      <button aria-label="Rename {account.name}" title="Rename" {disabled} onclick={startRenaming}
        >✎</button
      >
      {#if !account.active}
        <button
          aria-label="Remove {account.name}"
          title="Remove"
          {disabled}
          onclick={() => (mode = "confirmingRemoval")}>✕</button
        >
      {/if}
    </div>
  {/if}
</li>

<style>
  li {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 4px 6px 4px 4px;
    border-radius: var(--radius);
    background: var(--leather-raised);
    border: 1px solid transparent;
  }

  li.active {
    border-color: var(--orange);
  }

  .switch {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px;
    text-align: left;
    border-radius: 8px;
  }

  .switch:hover:not(:disabled) {
    background: var(--saddle);
  }

  .switch:disabled {
    opacity: 1;
  }

  .star {
    font-size: 18px;
    color: var(--orange);
    width: 18px;
    text-align: center;
  }

  .text {
    min-width: 0;
    display: flex;
    flex-direction: column;
  }

  .name {
    font-weight: 600;
  }

  .detail {
    font-size: 11.5px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .tools {
    display: flex;
    gap: 2px;
  }

  .tools button {
    width: 24px;
    height: 24px;
    border-radius: 6px;
    color: var(--muted);
  }

  .tools button:hover:not(:disabled) {
    color: var(--parchment);
    background: var(--saddle);
  }

  .rename {
    flex: 1;
    display: flex;
    gap: 6px;
    padding: 4px;
  }

  .rename input {
    flex: 1;
    min-width: 0;
  }

  .confirm {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 6px;
  }

  .buttons {
    display: flex;
    justify-content: flex-end;
    gap: 6px;
  }

  .danger {
    background: var(--danger);
  }
</style>
