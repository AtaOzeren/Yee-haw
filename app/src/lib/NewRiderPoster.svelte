<script lang="ts">
  import { focusOnMount } from "./focus";
  import { tornEdge } from "./looks";

  interface Props {
    order: number;
    disabled: boolean;
    onadd: (name: string) => void;
  }

  let { order, disabled, onadd }: Props = $props();

  let adding = $state(false);
  let name = $state("");

  function submit(event: SubmitEvent): void {
    event.preventDefault();
    const trimmed = name.trim();
    if (!trimmed) return;
    onadd(trimmed);
    name = "";
    adding = false;
  }

  function backOutOnEscape(event: KeyboardEvent): void {
    if (event.key === "Escape" && adding) {
      event.stopPropagation();
      adding = false;
    }
  }
</script>

<li class:adding style:--order={order}>
  {#if adding}
    <form class="torn-paper" style:clip-path={tornEdge("new-rider")} onsubmit={submit}>
      <span class="title display">New rider</span>
      <input
        type="text"
        placeholder="Name, e.g. Work"
        aria-label="New account name"
        maxlength="32"
        bind:value={name}
        onkeydown={backOutOnEscape}
        use:focusOnMount
      />
      <p class="hint">Log in to it once, after the first ride.</p>
      <div class="row">
        <button
          type="button"
          class="stamp-button quiet"
          onkeydown={backOutOnEscape}
          onclick={() => (adding = false)}>Back</button
        >
        <button
          type="submit"
          class="stamp-button"
          disabled={disabled || !name.trim()}
          onkeydown={backOutOnEscape}>Post it</button
        >
      </div>
    </form>
  {:else}
    <button class="empty" {disabled} onclick={() => (adding = true)}>
      <span class="plus" aria-hidden="true">+</span>
      <span class="title display">New rider</span>
      <span class="hint typewriter">Post a bounty</span>
    </button>
  {/if}
</li>

<style>
  li {
    height: 178px;
    animation: appear 420ms ease backwards;
    animation-delay: calc(var(--order) * 55ms);
  }

  @keyframes appear {
    from {
      opacity: 0;
    }
  }

  .empty {
    width: 100%;
    height: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 4px;
    border-radius: 3px;
    border: 2px dashed rgba(227, 207, 168, 0.35);
    color: var(--sand);
    transition:
      border-color 150ms ease,
      background 150ms ease;
  }

  .empty:hover:not(:disabled) {
    border-color: var(--orange);
    background: rgba(0, 0, 0, 0.15);
  }

  .plus {
    font-family: var(--font-display);
    font-size: 30px;
    line-height: 1;
    color: var(--orange);
  }

  .title {
    font-size: 15px;
  }

  .hint {
    margin: 0;
    font-size: 10px;
    opacity: 0.75;
  }

  .adding {
    filter: drop-shadow(0 3px 3px rgba(0, 0, 0, 0.55));
  }

  form {
    height: 100%;
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    justify-content: center;
    gap: 9px;
    padding: 12px 10px;
    text-align: center;
  }

  form .title {
    color: var(--brick);
  }

  input {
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
