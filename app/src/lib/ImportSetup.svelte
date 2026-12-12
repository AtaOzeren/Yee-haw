<script lang="ts">
  import type { BoardState, ImportAnswers } from "./api";
  import { focusOnMount } from "./focus";

  type LegacySetup = Extract<BoardState, { kind: "legacyFound" }>;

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

<form class="notice parchment" onsubmit={submit}>
  <h2 class="display">First ride</h2>
  <p>
    Found your claude-switch riders:
    {#if setup.active}
      <strong>{setup.active}</strong> is in the saddle,
    {/if}
    {setup.stored.join(", ")}
    {setup.stored.length === 1 ? "waits" : "wait"} by the stable. Nobody logs in again.
  </p>

  {#if setup.active === null}
    <label>
      <span>Name of the account logged in now</span>
      <input type="text" maxlength="32" bind:value={activeName} use:focusOnMount />
    </label>
  {/if}

  {#if asksOwner}
    <fieldset>
      <legend>Claude Code is logged in as <span class="typewriter">{setup.claudeCodeEmail}</span>. Whose login is it?</legend>
      {#each names as name (name)}
        <label class="choice">
          <input
            type="radio"
            name="owner"
            value={name}
            checked={name === chosenOwner}
            onchange={() => (owner = name)}
          />
          {name}{name === active ? " (in Claude Desktop now)" : ""}
        </label>
      {/each}
    </fieldset>
  {/if}

  <p class="typewriter note">The old claude-switch script must not be used afterwards.</p>
  <button type="submit" class="stamp-button" disabled={disabled || !active}>Bring 'em in</button>
</form>

<style>
  .notice {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 16px 16px 14px;
    margin: 6px 4px;
    transform: rotate(0.5deg);
  }

  h2 {
    margin: 0;
    font-size: 22px;
    color: var(--brick);
    text-align: center;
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
    border: 1.5px solid rgba(107, 62, 38, 0.45);
    border-radius: 3px;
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
    font-size: 11px;
    color: var(--ink-faded);
  }

  .stamp-button {
    align-self: center;
  }
</style>
