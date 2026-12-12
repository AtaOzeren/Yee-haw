<script lang="ts">
  import AvatarIcon from "./AvatarIcon.svelte";
  import { focusOnMount } from "./focus";

  interface Props {
    claudeCodeEmail: string | null;
    disabled: boolean;
    onsubmit: (name: string) => void;
  }

  let { claudeCodeEmail, disabled, onsubmit }: Props = $props();

  let name = $state("");

  function submit(event: SubmitEvent): void {
    event.preventDefault();
    if (name.trim()) onsubmit(name.trim());
  }
</script>

<form class="notice parchment" onsubmit={submit}>
  <span class="hat" aria-hidden="true"><AvatarIcon icon="hat" size={44} /></span>
  <h2 class="display">First ride</h2>
  <p>Howdy, partner! Give the Claude account that's logged in now a name.</p>
  {#if claudeCodeEmail}
    <p class="typewriter note">Claude Code is logged in as {claudeCodeEmail}.</p>
  {/if}
  <input
    type="text"
    placeholder="e.g. ata or Work"
    aria-label="Account name"
    maxlength="32"
    bind:value={name}
    use:focusOnMount
  />
  <button type="submit" class="stamp-button" disabled={disabled || !name.trim()}>Saddle up</button>
  <p class="typewriter note">More riders can join the board afterwards.</p>
</form>

<style>
  .notice {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 10px;
    padding: 18px 18px 16px;
    margin: 6px 4px;
    text-align: center;
    transform: rotate(-0.6deg);
  }

  .hat {
    color: var(--orange-deep);
  }

  h2 {
    margin: 0;
    font-size: 22px;
    color: var(--brick);
  }

  p {
    margin: 0;
  }

  .note {
    font-size: 11px;
    color: var(--ink-faded);
  }

  input {
    width: 100%;
    box-sizing: border-box;
    text-align: center;
  }
</style>
