<script lang="ts">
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

<form onsubmit={submit}>
  <h2>Howdy, partner!</h2>
  <p>Give the Claude account that is logged in now a name. You can add more accounts next.</p>
  {#if claudeCodeEmail}
    <p class="muted">Claude Code is logged in as {claudeCodeEmail}.</p>
  {/if}
  <input
    type="text"
    placeholder="e.g. ata or Work"
    aria-label="Account name"
    maxlength="32"
    bind:value={name}
    use:focusOnMount
  />
  <button type="submit" class="primary" disabled={disabled || !name.trim()}>Saddle up</button>
</form>

<style>
  form {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  h2 {
    margin: 0;
    font-size: 15px;
  }

  p {
    margin: 0;
  }
</style>
