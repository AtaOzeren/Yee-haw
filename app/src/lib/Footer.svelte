<script lang="ts">
  import { disable, enable, isEnabled } from "@tauri-apps/plugin-autostart";
  import { onMount } from "svelte";
  import { api } from "./api";

  let launchAtLogin = $state(false);
  let problem = $state<string | null>(null);

  async function toggleLaunchAtLogin(): Promise<void> {
    problem = null;
    try {
      if (launchAtLogin) {
        await disable();
      } else {
        await enable();
      }
      launchAtLogin = await isEnabled();
    } catch (error) {
      problem = `Launch at login could not be changed: ${String(error)}`;
    }
  }

  onMount(() => {
    isEnabled()
      .then((enabled) => (launchAtLogin = enabled))
      .catch((error: unknown) => (problem = `Launch at login is unknown: ${String(error)}`));
  });
</script>

<footer>
  <label>
    <input type="checkbox" checked={launchAtLogin} onchange={toggleLaunchAtLogin} />
    Launch at login
  </label>
  <button class="muted quit" onclick={() => api.quit()}>Quit</button>
</footer>
{#if problem}
  <p class="problem" role="alert">{problem}</p>
{/if}

<style>
  footer {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 10px 16px;
    border-top: 1px solid var(--saddle);
    font-size: 12px;
  }

  label {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  input {
    accent-color: var(--orange);
    margin: 0;
  }

  .quit:hover {
    color: var(--parchment);
  }

  .problem {
    margin: 0;
    padding: 0 16px 10px;
    font-size: 11.5px;
    color: var(--danger);
  }
</style>
