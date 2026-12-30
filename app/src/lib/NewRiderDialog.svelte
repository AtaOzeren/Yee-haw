<script lang="ts">
  import type { Board } from "./api";
  import Dialog from "./Dialog.svelte";
  import { focusOnMount } from "./focus";
  import { joiningOf, SERVICES, wordsOf, type ServiceName } from "./services";

  interface Props {
    board: Board;
    /** The service chosen so far; it starts as the one of the open tab. */
    service: ServiceName;
    disabled: boolean;
    onadd: (name: string) => void;
    oncancel: () => void;
  }

  let { board, service = $bindable(), disabled, onadd, oncancel }: Props = $props();

  let name = $state("");

  const joining = $derived(joiningOf(board[service]));
  const words = $derived(wordsOf(service));
  const canJoin = $derived(joining.kind !== "closed" && name.trim() !== "");

  function submit(event: SubmitEvent): void {
    event.preventDefault();
    if (canJoin) onadd(name.trim());
  }
</script>

<Dialog labelledby="new-rider-title" width={300}>
  <form onsubmit={submit}>
    <h2 id="new-rider-title" class="display">New rider</h2>
    <fieldset>
      <legend>Is it a Claude or a ChatGPT account?</legend>
      {#each SERVICES as option (option)}
        {@const state = joiningOf(board[option])}
        <label class="choice" class:closed={state.kind === "closed"}>
          <input
            type="radio"
            name="service"
            value={option}
            disabled={state.kind === "closed"}
            bind:group={service}
          />
          <span class="display">{wordsOf(option).name}</span>
          <span class="typewriter detail">
            {state.kind === "closed" ? state.reason : wordsOf(option).cli}
          </span>
        </label>
      {/each}
    </fieldset>
    <input
      type="text"
      placeholder="Name, e.g. Work"
      aria-label="New account name"
      maxlength="32"
      bind:value={name}
      use:focusOnMount
    />
    <p class="typewriter hint">
      {#if joining.kind === "name"}
        Your first {words.name} rider: this names the account that's logged in now{joining.signedInAs
          ? `, ${joining.signedInAs}`
          : ""}.
      {:else}
        You log in to {words.name} with it once, after the first ride.
      {/if}
    </p>
    <div class="row">
      <button type="button" class="stamp-button quiet" onclick={oncancel}>Back</button>
      <button type="submit" class="stamp-button" disabled={disabled || !canJoin}>Post it</button>
    </div>
  </form>
</Dialog>

<style>
  h2 {
    margin: 0;
    font-size: 20px;
    color: var(--brick);
  }

  fieldset {
    width: 100%;
    margin: 0;
    padding: 0;
    border: none;
    display: flex;
    gap: 8px;
  }

  legend {
    width: 100%;
    margin-bottom: 7px;
    padding: 0;
    text-align: center;
  }

  /* Two small notices side by side; the chosen one is ringed in ink. */
  .choice {
    position: relative;
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 2px;
    padding: 9px 6px 8px;
    border-radius: 4px;
    box-shadow: inset 0 0 0 1.5px var(--dune);
    cursor: pointer;
  }

  .choice input {
    position: absolute;
    inset: 0;
    margin: 0;
    opacity: 0;
    cursor: inherit;
  }

  .choice .display {
    font-size: 15px;
  }

  .choice:hover:not(.closed) {
    background: rgba(107, 62, 38, 0.1);
  }

  .choice:has(input:checked) {
    color: var(--brick);
    background: rgba(107, 62, 38, 0.14);
    box-shadow: inset 0 0 0 2px var(--orange-deep);
  }

  .choice:has(input:focus-visible) {
    outline: 2px solid var(--orange);
    outline-offset: 2px;
  }

  .closed {
    opacity: 0.55;
    cursor: default;
  }

  .detail,
  .hint {
    font-size: 11px;
    color: var(--ink-faded);
  }

  .hint {
    margin: 0;
    overflow-wrap: anywhere;
  }

  input[type="text"] {
    width: 100%;
    box-sizing: border-box;
    text-align: center;
  }

  .row {
    display: flex;
    gap: 8px;
  }
</style>
