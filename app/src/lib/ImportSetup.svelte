<script lang="ts">
  import type { ImportAnswers, PanelState } from "./api";
  import { focusOnMount } from "./focus";

  type LegacySetup = Extract<PanelState, { kind: "legacyFound" }>;

  interface Props {
    setup: LegacySetup;
    disabled: boolean;
    onsubmit: (answers: Omit<ImportAnswers, "sessions">) => void;
  }

  let { setup, disabled, onsubmit }: Props = $props();

  let activeName = $state("");
  let owner = $state("");

  const active = $derived(setup.active ?? activeName.trim());
  const names = $derived(active ? [active, ...setup.stored] : setup.stored);
  // With a single account the Claude Code login can only be that account's.
  const asksOwner = $derived(setup.claudeCodeEmail !== null && names.length > 1);
  const chosenOwner = $derived(owner || active);

  function submit(event: SubmitEvent): void {
    event.preventDefault();
    onsubmit({
      activeName: setup.active === null ? activeName.trim() : null,
      claudeCodeOwner: asksOwner ? chosenOwner : null,
    });
  }
</script>

<form onsubmit={submit}>
  <h2>Found your claude-switch accounts</h2>
  <p>
    {#if setup.active}
      <strong>{setup.active}</strong> is in use;
    {/if}
    {setup.stored.join(", ")}
    {setup.stored.length === 1 ? "is" : "are"} waiting. Nobody has to log in again.
  </p>

  {#if setup.active === null}
    <label>
      Name of the account logged in now
      <input type="text" maxlength="32" bind:value={activeName} use:focusOnMount />
    </label>
  {/if}

  {#if asksOwner}
    <fieldset>
      <legend>Claude Code is logged in as {setup.claudeCodeEmail}. Whose login is it?</legend>
      {#each names as name (name)}
        <label class="choice">
          <input type="radio" name="owner" value={name} checked={name === chosenOwner} onchange={() => (owner = name)} />
          {name}{name === active ? " (in use in Claude Desktop)" : ""}
        </label>
      {/each}
    </fieldset>
  {/if}

  <p class="muted note">The old claude-switch script must not be used afterwards.</p>
  <button type="submit" class="primary" disabled={disabled || !active}>Bring them in</button>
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

  label {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  fieldset {
    margin: 0;
    padding: 8px 10px;
    border: 1px solid var(--saddle);
    border-radius: var(--radius);
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  legend {
    padding: 0 4px;
  }

  .choice {
    flex-direction: row;
    align-items: center;
    gap: 8px;
  }

  .note {
    font-size: 11.5px;
  }
</style>
