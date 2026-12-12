<script lang="ts">
  import { focusOnMount } from "./focus";

  interface Props {
    disabled: boolean;
    onadd: (name: string) => void;
  }

  let { disabled, onadd }: Props = $props();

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

  function cancelOnEscape(event: KeyboardEvent): void {
    if (event.key === "Escape") {
      event.stopPropagation();
      adding = false;
    }
  }
</script>

{#if adding}
  <form onsubmit={submit}>
    <input
      type="text"
      placeholder="Account name, e.g. Work"
      aria-label="New account name"
      maxlength="32"
      bind:value={name}
      onkeydown={cancelOnEscape}
      use:focusOnMount
    />
    <button type="submit" class="primary" disabled={disabled || !name.trim()}>Add</button>
  </form>
  <p class="muted hint">You log in to it once, after the first switch.</p>
{:else}
  <button class="secondary add" {disabled} onclick={() => (adding = true)}>+ New rider</button>
{/if}

<style>
  form {
    display: flex;
    gap: 6px;
  }

  input {
    flex: 1;
    min-width: 0;
  }

  .add {
    width: 100%;
    border-style: dashed;
  }

  .hint {
    margin: 6px 2px 0;
    font-size: 11.5px;
  }
</style>
