<script lang="ts">
  import { disable, enable, isEnabled } from "@tauri-apps/plugin-autostart";
  import { onMount } from "svelte";
  import { api } from "./api";

  interface Props {
    onabout: () => void;
  }

  let { onabout }: Props = $props();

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

{#if problem}
  <p class="problem typewriter" role="alert">{problem}</p>
{/if}
<footer>
  <label>
    <input type="checkbox" checked={launchAtLogin} onchange={toggleLaunchAtLogin} />
    Launch at login
  </label>
  <div class="links">
    <button onclick={onabout}>About</button>
    <button onclick={() => api.quit()}>Quit</button>
  </div>
</footer>

<style>
  footer {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 10px 16px 11px;
    font-size: 12px;
    color: var(--sand);
    background:
      var(--grain),
      linear-gradient(to bottom, var(--leather-light), var(--leather));
    box-shadow: inset 0 1px 0 rgba(227, 207, 168, 0.12);
    /* Saddle stitching */
    outline: 1px dashed rgba(227, 207, 168, 0.3);
    outline-offset: -5px;
  }

  label {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  input {
    margin: 0;
  }

  .links {
    display: flex;
    gap: 14px;
  }

  .links button:hover {
    color: var(--orange);
  }

  .problem {
    margin: 0;
    padding: 6px 16px;
    font-size: 11px;
    color: var(--parchment);
    background: var(--brick);
  }
</style>
