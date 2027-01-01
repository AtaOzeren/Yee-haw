<script lang="ts">
  // One card of the menu. At rest the table hides all but its rank and name; under the pointer
  // it rises and shows its picture, and its neighbors move aside.
  import CardIcon, { type CardIconName } from "./CardIcon.svelte";
  import type { Pose } from "./hand";
  import SuitPip, { type Suit } from "./SuitPip.svelte";

  interface Props {
    title: string;
    rank: string;
    suit: Suit;
    icon: CardIconName;
    pose: Pose;
    /** The page this card leads to is open, so the card stays up. */
    open?: boolean;
    /** Only for a card that is a switch: it shows its face while on and its back while off. */
    on?: boolean;
    disabled?: boolean;
    onplay: () => void;
  }

  let { title, rank, suit, icon, pose, open = false, on, disabled = false, onplay }: Props =
    $props();

  const isSwitch = $derived(on !== undefined);
</script>

<button
  class="playing-card"
  class:open
  class:face-down={on === false}
  class:red={suit === "diamonds"}
  role={isSwitch ? "switch" : undefined}
  aria-checked={on}
  aria-current={open ? "page" : undefined}
  aria-label={title}
  {disabled}
  onclick={onplay}
>
  <!-- From the outside in: steps aside, leans in the fan, rises, turns over. -->
  <span class="aside">
    <span class="fanned" style:--drop="{pose.dropPx}px" style:--lean="{pose.leanDegrees}deg">
      <span class="lifted">
        <span class="turned">
          <span class="side face">
            <span class="corner display">{rank}<SuitPip {suit} /></span>
            <span class="corner right">
              {#if isSwitch}
                <span class="state typewriter">on</span>
              {:else}
                <SuitPip {suit} />
              {/if}
            </span>
            <span class="title display">{title}</span>
            <span class="picture"><CardIcon {icon} /></span>
          </span>
          {#if isSwitch}
            <span class="side back">
              <span class="corner right"><span class="state typewriter">off</span></span>
              <span class="title display">{title}</span>
            </span>
          {/if}
        </span>
      </span>
    </span>
  </span>
</button>

<style>
  .playing-card {
    --printed-border:
      inset 0 0 0 4px rgba(244, 233, 216, 0.7), inset 0 0 0 5px rgba(107, 62, 38, 0.4);
    position: relative;
    width: 118px;
    height: 100%;
    outline: none;
  }

  .playing-card:disabled {
    opacity: 1;
  }

  .playing-card:disabled .side {
    filter: brightness(0.72);
  }

  .playing-card:is(:hover, :focus-visible) {
    z-index: 1;
  }

  /* Wider than the button, so the cards overlap, and longer than the table lets one see. */
  .aside {
    position: absolute;
    top: 0;
    left: -11px;
    width: calc(100% + 22px);
    height: 190px;
    transition:
      translate 340ms cubic-bezier(0.22, 1, 0.36, 1),
      rotate 340ms cubic-bezier(0.22, 1, 0.36, 1);
  }

  :global(.playing-card:is(:hover, :focus-visible)) ~ .playing-card .aside {
    translate: 13px 0;
  }

  .playing-card:has(~ :global(.playing-card:is(:hover, :focus-visible))) .aside {
    translate: -13px 0;
  }

  :global(.playing-card:is(:hover, :focus-visible)) + .playing-card .aside {
    rotate: 1.4deg;
  }

  .playing-card:has(+ :global(.playing-card:is(:hover, :focus-visible))) .aside {
    rotate: -1.4deg;
  }

  .fanned,
  .lifted,
  .turned,
  .side {
    position: absolute;
    inset: 0;
  }

  .fanned {
    transform: translateY(var(--drop)) rotate(var(--lean));
    transform-origin: 50% 120%;
  }

  .lifted {
    perspective: 900px;
    transition: transform 360ms cubic-bezier(0.25, 1.5, 0.5, 1);
  }

  .playing-card:is(:hover, :focus-visible, .open) .lifted {
    transform: translateY(calc(-1 * var(--card-lift)));
  }

  .turned {
    transform-style: preserve-3d;
    transition: transform 600ms cubic-bezier(0.4, 1.3, 0.5, 1);
  }

  .face-down .turned,
  .back {
    transform: rotateY(180deg);
  }

  /* Past the middle of the turn the far side is gone for good, also where a web view paints the
     backs of turned elements. */
  .face-down .face,
  .playing-card:not(.face-down) .back {
    visibility: hidden;
    transition: visibility 0s 300ms;
  }

  .side {
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    align-items: center;
    padding-top: 28px;
    border-radius: 9px;
    color: var(--ink);
    -webkit-backface-visibility: hidden;
    backface-visibility: hidden;
    transition: box-shadow 300ms ease;
  }

  .face {
    background:
      var(--paper-noise),
      radial-gradient(circle at 8% 4%, rgba(107, 62, 38, 0.26), transparent 26%),
      radial-gradient(circle at 96% 30%, rgba(107, 62, 38, 0.16), transparent 24%),
      linear-gradient(165deg, var(--parchment) 45%, var(--sand));
    box-shadow:
      var(--printed-border),
      0 0 0 1px var(--saddle),
      -3px 2px 8px rgba(0, 0, 0, 0.45);
  }

  .red .face {
    color: var(--brick);
  }

  .playing-card:is(:hover, :focus-visible) .face {
    box-shadow:
      var(--printed-border),
      0 0 0 1px var(--saddle),
      0 14px 22px rgba(0, 0, 0, 0.6);
  }

  /* The card of the open page is ringed like the account in use on the board. */
  .playing-card:is(.open, :focus-visible) .side {
    box-shadow:
      var(--printed-border),
      0 0 0 2.5px var(--orange),
      0 0 22px rgba(246, 180, 106, 0.6);
  }

  /* A red back, woven with gold. */
  .back {
    background:
      repeating-linear-gradient(45deg, rgba(246, 180, 106, 0.24) 0 2px, transparent 2px 10px),
      repeating-linear-gradient(-45deg, rgba(246, 180, 106, 0.24) 0 2px, transparent 2px 10px),
      var(--brick);
    box-shadow:
      0 0 0 1px var(--leather-deep),
      inset 0 0 0 5px var(--parchment),
      inset 0 0 0 6px var(--saddle),
      -3px 2px 8px rgba(0, 0, 0, 0.45);
  }

  .corner {
    position: absolute;
    top: 8px;
    left: 11px;
    display: flex;
    align-items: center;
    gap: 3px;
    font-size: 17px;
    line-height: 18px;
    letter-spacing: 0;
  }

  .corner.right {
    left: auto;
    right: 11px;
  }

  .state {
    font-size: 12px;
    font-weight: 700;
  }

  .title {
    font-size: 14px;
    line-height: 18px;
    letter-spacing: 0.02em;
    white-space: nowrap;
  }

  /* The red card's name is the longest of the hand. */
  .red .title {
    font-size: 13px;
  }

  .back :is(.title, .state) {
    color: var(--ink);
    background: var(--parchment);
    border-radius: 2px;
  }

  .back .title {
    padding: 0 5px;
    box-shadow: 0 0 0 1.5px var(--saddle);
  }

  .back .state {
    padding: 0 4px;
    line-height: 15px;
  }

  /* Just below what shows at rest. Hidden until the card rises, as the table's curve may leave
     a little more of the outer cards in sight. */
  .picture {
    position: absolute;
    top: 60px;
    height: 32px;
    color: var(--saddle);
    opacity: 0;
    transition:
      color 200ms ease,
      opacity 200ms ease;
  }

  .playing-card:is(:hover, :focus-visible, .open) .picture {
    opacity: 1;
  }

  .red .picture,
  .playing-card:is(:hover, .open) .picture {
    color: var(--orange-deep);
  }

  /* In a narrow window the cards share its width, lean less and their names take two lines. */
  @media (max-width: 640px) {
    .playing-card {
      width: min(118px, (100vw - 60px) / var(--card-count));
    }

    .fanned {
      transform: translateY(var(--drop)) rotate(calc(var(--lean) / 2));
    }

    /* The next card covers the right edge, so what is printed keeps to the left of it. */
    .side {
      padding: 26px 14px 0 0;
    }

    .corner.right {
      right: 19px;
    }

    .title,
    .red .title {
      max-width: calc(100% - 12px);
      box-sizing: border-box;
      font-size: 12px;
      line-height: 14px;
      text-align: center;
      white-space: normal;
    }
  }
</style>
