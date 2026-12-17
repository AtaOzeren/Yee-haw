<script lang="ts">
  import { rollAcross, WEED_SIZE_PX } from "./rolling";

  interface Props {
    label: string;
  }

  let { label }: Props = $props();

  /** Zero until the trail is laid out; the tumbleweed waits for it to know how far to roll. */
  let trailWidth = $state(0);
  const roll = $derived(rollAcross(trailWidth));
</script>

<!-- Shown while a request runs: a tumbleweed rolls along the bottom of the board, from one edge
     to the other. -->
<div class="trail" role="status" bind:clientWidth={trailWidth}>
  {#if trailWidth > 0}
    <span class="roller" style:--crossing="{roll.crossingSeconds}s" aria-hidden="true">
      <svg
        class="weed"
        width={WEED_SIZE_PX}
        height={WEED_SIZE_PX}
        viewBox="0 0 32 32"
        style:--turn="{roll.turnSeconds}s"
      >
        <g fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round">
          <ellipse cx="16" cy="16" rx="13" ry="12" />
          <ellipse cx="16" cy="16" rx="12" ry="7" transform="rotate(35 16 16)" />
          <ellipse cx="16" cy="16" rx="12" ry="7" transform="rotate(-40 16 16)" />
          <ellipse cx="16" cy="16" rx="7" ry="11" transform="rotate(10 16 16)" />
          <path d="M6 12c4 2 7 1 10 5s7 5 10 3M9 24c2-5 6-7 9-12s5-6 6-7" />
        </g>
      </svg>
    </span>
  {/if}
  <span class="label typewriter">{label}</span>
</div>

<style>
  .trail {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: center;
    height: 34px;
    overflow: hidden;
    color: var(--sand);
    background: linear-gradient(to bottom, rgba(0, 0, 0, 0.25), rgba(0, 0, 0, 0.1));
    border-top: 1px solid rgba(227, 207, 168, 0.15);
  }

  .label {
    position: relative;
    font-size: 12px;
    text-shadow: 0 1px 2px rgba(0, 0, 0, 0.8);
  }

  /* Carries the tumbleweed across and bounces it; the drawing inside only turns. */
  .roller {
    position: absolute;
    left: 0;
    bottom: 3px;
    display: block;
    line-height: 0;
    animation:
      cross var(--crossing) linear infinite,
      bounce 0.65s ease-in-out infinite alternate;
  }

  .weed {
    display: block;
    color: #a88a5c;
    animation: turn var(--turn) linear infinite;
  }

  /* From just past the left edge to just past the right one, whatever the trail's width. */
  @keyframes cross {
    from {
      left: 0;
      transform: translateX(-100%);
    }
    to {
      left: 100%;
      transform: translateX(0);
    }
  }

  @keyframes turn {
    to {
      transform: rotate(1turn);
    }
  }

  @keyframes bounce {
    from {
      bottom: 2px;
    }
    to {
      bottom: 9px;
    }
  }
</style>
