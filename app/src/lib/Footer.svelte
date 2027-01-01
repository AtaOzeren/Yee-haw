<script lang="ts">
  import { disable, enable, isEnabled } from "@tauri-apps/plugin-autostart";
  import { onMount } from "svelte";

  import type { Page } from "./pages";

  interface Props {
    /** Opens the new rider dialog; null while there is no board of accounts to add one to. */
    onnewrider: (() => void) | null;
    /** Opens the Pony Express page; null where no chats can be sent. */
    onexpress: (() => void) | null;
    /** True while a request runs, so no rider is added meanwhile. */
    disabled: boolean;
    /** The page that is open, whose link is marked. */
    page: Page;
    onabout: () => void;
    /** Asks before Yee-haw quits. */
    onquit: () => void;
  }

  let { onnewrider, onexpress, disabled, page, onabout, onquit }: Props = $props();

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
  <button class="toggle" role="switch" aria-checked={launchAtLogin} onclick={toggleLaunchAtLogin}>
    <span class="rail" aria-hidden="true">
      <span class="buckle">
        <svg width="10" height="10" viewBox="0 0 10 10">
          <path d="M5 .6l1.3 2.7 3 .4-2.2 2.1.5 3L5 7.4 2.4 8.8l.5-3L.7 3.7l3-.4Z" />
        </svg>
      </span>
    </span>
    Launch at login
  </button>
  <div class="links">
    {#if onexpress}
      <button aria-current={page === "express" ? "page" : undefined} {disabled} onclick={onexpress}
        >Pony Express</button
      >
    {/if}
    {#if onnewrider}
      <button {disabled} onclick={onnewrider}>New rider</button>
    {/if}
    <button aria-current={page === "about" ? "page" : undefined} onclick={onabout}>About</button>
    <button onclick={onquit}>Quit</button>
  </div>
</footer>

<style>
  footer {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 6px 14px;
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

  /* A leather strap with stitching; the brass buckle slides over and the strap turns orange. */
  .toggle {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .rail {
    position: relative;
    width: 32px;
    height: 16px;
    border-radius: 8px;
    background: #1d120c;
    box-shadow:
      inset 0 1px 3px rgba(0, 0, 0, 0.7),
      0 0 0 1px rgba(227, 207, 168, 0.18);
    transition: background 180ms ease;
  }

  .rail::before {
    content: "";
    position: absolute;
    inset: 3px 5px;
    border-top: 1px dashed rgba(227, 207, 168, 0.35);
    top: 7px;
  }

  .buckle {
    position: absolute;
    top: 1px;
    left: 1px;
    width: 14px;
    height: 14px;
    display: grid;
    place-items: center;
    border-radius: 50%;
    background: radial-gradient(circle at 35% 30%, #f3dc9a, #c49a43 55%, #7c5a1e);
    box-shadow:
      0 1px 2px rgba(0, 0, 0, 0.6),
      inset 0 -1px 1px rgba(0, 0, 0, 0.25);
    transition: transform 180ms cubic-bezier(0.3, 1.3, 0.6, 1);
  }

  .buckle svg {
    fill: #6a4a14;
  }

  .toggle[aria-checked="true"] .rail {
    background: var(--orange-deep);
  }

  .toggle[aria-checked="true"] .rail::before {
    border-top-color: rgba(43, 27, 18, 0.45);
  }

  .toggle[aria-checked="true"] .buckle {
    transform: translateX(16px) rotate(144deg);
  }

  .toggle:hover .rail {
    box-shadow:
      inset 0 1px 3px rgba(0, 0, 0, 0.7),
      0 0 0 1px rgba(217, 119, 87, 0.6);
  }

  .links {
    display: flex;
    gap: 14px;
  }

  .links button[aria-current="page"],
  .links button:hover:not(:disabled) {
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
