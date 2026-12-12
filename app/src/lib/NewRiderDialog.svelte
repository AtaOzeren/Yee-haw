<script lang="ts">
  import Dialog from "./Dialog.svelte";
  import { focusOnMount } from "./focus";

  interface Props {
    disabled: boolean;
    onadd: (name: string) => void;
    oncancel: () => void;
  }

  let { disabled, onadd, oncancel }: Props = $props();

  let name = $state("");

  function submit(event: SubmitEvent): void {
    event.preventDefault();
    const trimmed = name.trim();
    if (trimmed) onadd(trimmed);
  }
</script>

<Dialog labelledby="new-rider-title" width={250}>
  <form onsubmit={submit}>
    <h2 id="new-rider-title" class="display">New rider</h2>
    <p class="typewriter">Post a bounty for another Claude account.</p>
    <input
      type="text"
      placeholder="Name, e.g. Work"
      aria-label="New account name"
      maxlength="32"
      bind:value={name}
      use:focusOnMount
    />
    <p class="hint">You log in to it once, after the first ride.</p>
    <div class="row">
      <button type="button" class="stamp-button quiet" onclick={oncancel}>Back</button>
      <button type="submit" class="stamp-button" disabled={disabled || !name.trim()}>Post it</button>
    </div>
  </form>
</Dialog>

<style>
  h2 {
    margin: 0;
    font-size: 20px;
    color: var(--brick);
  }

  p {
    margin: 0;
    font-size: 11px;
    color: var(--ink-faded);
  }

  input {
    width: 100%;
    box-sizing: border-box;
    text-align: center;
  }

  .row {
    display: flex;
    gap: 8px;
  }
</style>
