<script lang="ts">
  // The menu at the bottom of the window: the Dead Man's Hand, behind the edge of a card table.
  // Aces and eights for the pages and actions; the fifth card, which nobody ever saw, is the
  // switch for launching at login.
  import { disable, enable, isEnabled } from "@tauri-apps/plugin-autostart";
  import { onMount, type ComponentProps } from "svelte";

  import { poseOf } from "./hand";
  import type { Page } from "./pages";
  import PlayingCard from "./PlayingCard.svelte";

  interface Props {
    /** Opens the new rider dialog; null while there is no board of accounts to add one to. */
    onnewrider: (() => void) | null;
    /** Opens the Pony Express page; null where no chats can be sent. */
    onexpress: (() => void) | null;
    /** True while a request runs, so no rider is added meanwhile. */
    disabled: boolean;
    /** The page that is open, whose card stays up. */
    page: Page;
    onabout: () => void;
    /** Asks before Yee-haw quits. */
    onquit: () => void;
  }

  type Card = Omit<ComponentProps<typeof PlayingCard>, "pose">;

  let { onnewrider, onexpress, disabled, page, onabout, onquit }: Props = $props();

  let launchAtLogin = $state(false);
  let problem = $state<string | null>(null);

  const loginCard = $derived<Card>({
    title: "Launch at login",
    rank: "J",
    suit: "diamonds",
    icon: "sunrise",
    on: launchAtLogin,
    onplay: toggleLaunchAtLogin,
  });

  const expressCard = $derived<Card | null>(
    onexpress && {
      title: "Pony Express",
      rank: "A",
      suit: "spades",
      icon: "letter",
      open: page === "express",
      disabled,
      onplay: onexpress,
    },
  );

  const newRiderCard = $derived<Card | null>(
    onnewrider && {
      title: "New rider",
      rank: "A",
      suit: "clubs",
      icon: "new-rider",
      disabled,
      onplay: onnewrider,
    },
  );

  const aboutCard = $derived<Card>({
    title: "About",
    rank: "8",
    suit: "spades",
    icon: "newspaper",
    open: page === "about",
    onplay: onabout,
  });

  const quitCard = $derived<Card>({
    title: "Quit",
    rank: "8",
    suit: "clubs",
    icon: "signpost",
    onplay: onquit,
  });

  const hand = $derived(
    [loginCard, expressCard, newRiderCard, aboutCard, quitCard].filter((card) => card !== null),
  );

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
  <nav class="hand" class:low={disabled} aria-label="Menu" style:--card-count={hand.length}>
    {#each hand as card, index (card.title)}
      <PlayingCard {...card} pose={poseOf(index, hand.length)} />
    {/each}
  </nav>
  <!-- The padded edge of the table, closed with brass tacks; it stretches with the window. -->
  <svg class="table" viewBox="0 0 940 64" preserveAspectRatio="none" aria-hidden="true">
    <defs>
      <linearGradient id="table-leather" x1="0" y1="0" x2="0" y2="1">
        <stop offset="0" style="stop-color: var(--mesa)" />
        <stop offset="0.28" style="stop-color: var(--saddle)" />
        <stop offset="1" style="stop-color: var(--leather-deep)" />
      </linearGradient>
    </defs>
    <path d="M0 34Q470-26 940 34V64H0Z" fill="url(#table-leather)" />
    <path class="seam" d="M0 34Q470-26 940 34" />
    <path class="tack-shadows" d="M0 44Q470-16 940 44" />
    <path class="tacks" d="M0 43Q470-17 940 43" />
  </svg>
</footer>

<style>
  footer {
    position: relative;
    flex: none;
    height: 104px;
  }

  .hand {
    position: absolute;
    inset: 0;
    /* Keeps every card, also a raised one, behind the table. */
    isolation: isolate;
    display: flex;
    justify-content: center;
  }

  /* While a request runs, its tumbleweed rolls right above the hand. */
  .low {
    --card-lift: 0px;
  }

  .table {
    position: absolute;
    left: 0;
    bottom: 0;
    width: 100%;
    height: 46px;
    pointer-events: none;
    filter: drop-shadow(0 -4px 7px rgba(0, 0, 0, 0.5));
  }

  .seam,
  .tacks,
  .tack-shadows {
    fill: none;
    vector-effect: non-scaling-stroke;
  }

  .seam {
    stroke: var(--dune);
    stroke-width: 1.5px;
    stroke-opacity: 0.75;
  }

  /* Dots: dashes with no length and round ends. */
  .tacks,
  .tack-shadows {
    stroke-linecap: round;
    stroke-dasharray: 0.1 18;
  }

  .tacks {
    stroke: var(--gold);
    stroke-width: 3.6px;
  }

  .tack-shadows {
    stroke: var(--leather-deep);
    stroke-width: 5px;
  }

  .problem {
    position: relative;
    /* Above a raised card, which would cover it. */
    z-index: 1;
    margin: 0;
    padding: 6px 16px;
    font-size: 11px;
    color: var(--parchment);
    background: var(--brick);
  }
</style>
