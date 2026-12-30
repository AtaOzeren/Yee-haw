<script lang="ts">
  import AvatarIcon from "./AvatarIcon.svelte";
  import { claudeNeedsDesktop } from "./platform";
  import { wordsOf, type ServiceName } from "./services";

  interface Props {
    service: ServiceName;
    /** What went wrong reading the accounts; null when the service is not on this computer. */
    trouble: string | null;
  }

  let { service, trouble }: Props = $props();

  const words = $derived(wordsOf(service));
  const app = $derived(
    words.desktopApp === words.name ? `the ${words.name} app` : words.desktopApp,
  );
  const needed = $derived(
    service === "claude" && claudeNeedsDesktop ? app : `${app} or ${words.cli}`,
  );
</script>

<!-- A tab without posters: the service is not installed, or its accounts cannot be read. -->
<div class="notice parchment" role={trouble ? "alert" : undefined}>
  <span class="icon" aria-hidden="true"><AvatarIcon icon="wagon-wheel" size={44} /></span>
  {#if trouble}
    <h2 class="display">Trouble in town</h2>
    <p>The {words.name} accounts cannot be read.</p>
    <p class="typewriter note">{trouble}</p>
  {:else}
    <h2 class="display">Not in town yet</h2>
    <p>Yee-haw found no {words.name} on this computer.</p>
    <p class="typewriter note">Install {needed}, log in, and come back.</p>
  {/if}
</div>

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

  .icon {
    color: var(--saddle);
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
    user-select: text;
    -webkit-user-select: text;
    overflow-wrap: anywhere;
  }
</style>
