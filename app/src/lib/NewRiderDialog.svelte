<script lang="ts">
  import Dialog from "./Dialog.svelte";
  import { focusOnMount } from "./focus";
  import { tornEdge } from "./looks";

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

<Dialog>
  <!-- The shadow is a filter on the wrapper, so it follows the torn edge of the poster. -->
  <div class="shadow" role="dialog" aria-modal="true" aria-labelledby="new-rider-title">
    <form class="torn-paper" style:clip-path={tornEdge("new-rider")} onsubmit={submit}>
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
        <button type="submit" class="stamp-button" disabled={disabled || !name.trim()}
          >Post it</button
        >
      </div>
    </form>
  </div>
</Dialog>

<style>
  .shadow {
    filter: drop-shadow(0 6px 8px rgba(0, 0, 0, 0.6));
  }

  form {
    width: 250px;
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 10px;
    padding: 22px 20px 20px;
    text-align: center;
  }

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
