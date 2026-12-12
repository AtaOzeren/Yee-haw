<script lang="ts">
  import { getVersion } from "@tauri-apps/api/app";
  import { onMount } from "svelte";
  import AvatarIcon from "./AvatarIcon.svelte";

  interface Props {
    onclose: () => void;
  }

  let { onclose }: Props = $props();

  let version = $state<string | null>(null);

  onMount(() => {
    // The version is a detail; without it the card still says everything it must.
    getVersion()
      .then((value) => (version = value))
      .catch(() => (version = null));
  });
</script>

<div class="veil">
  <div class="card parchment" role="dialog" aria-modal="true" aria-labelledby="about-title">
    <span class="hat" aria-hidden="true"><AvatarIcon icon="hat" size={40} /></span>
    <h2 id="about-title" class="display">Yee-haw</h2>
    {#if version}
      <p class="typewriter version">Version {version}</p>
    {/if}
    <p>Switch Claude Desktop and Claude Code between your accounts.</p>
    <p>Free and open source under the MIT license.</p>
    <p class="fine typewriter">
      Not affiliated with or endorsed by Anthropic. Claude is a trademark of Anthropic.
    </p>
    <button class="stamp-button" onclick={onclose}>Back to the board</button>
  </div>
</div>

<style>
  .veil {
    position: absolute;
    inset: 0;
    z-index: 5;
    display: grid;
    place-items: center;
    background: rgba(20, 12, 8, 0.6);
    animation: fade 160ms ease;
  }

  @keyframes fade {
    from {
      opacity: 0;
    }
  }

  .card {
    width: 260px;
    padding: 18px 18px 16px;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 7px;
    text-align: center;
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
    font-size: 12px;
  }

  .version {
    color: var(--ink-faded);
  }

  .fine {
    margin: 4px 0 6px;
    font-size: 10px;
    color: var(--ink-faded);
  }
</style>
