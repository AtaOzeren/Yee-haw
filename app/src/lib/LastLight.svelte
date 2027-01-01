<script lang="ts">
  // The sky just after sunset, behind every page: a glow, a thin bright line and dark ground.
  // Purely decorative: it never takes clicks and hides from screen readers.

  // Both drawings share one frame, which fills the window and is anchored to its bottom right.
  const WIDTH = 940;
  const HEIGHT = 612;
  const HORIZON = 470;
  const GLOW_HEIGHT = 240;
  const LINE_HEIGHT = 1.6;

  const frame = { viewBox: `0 0 ${WIDTH} ${HEIGHT}`, preserveAspectRatio: "xMaxYMax slice" };
</script>

<div class="last-light" aria-hidden="true">
  <!-- On its own, so that the glow breathes without the rest being painted again -->
  <svg class="glow" {...frame}>
    <defs>
      <linearGradient id="afterglow" x1="0" y1="0" x2="0" y2="1">
        <stop offset="0" style="stop-color: var(--orange-deep); stop-opacity: 0" />
        <stop offset="0.62" style="stop-color: var(--orange-deep); stop-opacity: 0.34" />
        <stop offset="0.9" style="stop-color: var(--orange); stop-opacity: 0.8" />
        <stop offset="1" style="stop-color: var(--gold)" />
      </linearGradient>
      <radialGradient
        id="afterglow-reach"
        cx="690"
        cy={HORIZON}
        r="520"
        gradientTransform="translate(0 {HORIZON / 2}) scale(1 0.5)"
        gradientUnits="userSpaceOnUse"
      >
        <stop offset="0" stop-color="#fff" />
        <stop offset="0.45" stop-color="#fff" stop-opacity="0.55" />
        <stop offset="1" stop-color="#fff" stop-opacity="0" />
      </radialGradient>
      <mask id="afterglow-mask">
        <rect width={WIDTH} height={HEIGHT} fill="url(#afterglow-reach)" />
      </mask>
    </defs>
    <rect
      y={HORIZON - GLOW_HEIGHT}
      width={WIDTH}
      height={GLOW_HEIGHT}
      fill="url(#afterglow)"
      mask="url(#afterglow-mask)"
    />
  </svg>
  <svg {...frame}>
    <defs>
      <linearGradient id="night-ground" x1="0" y1="0" x2="0" y2="1">
        <stop offset="0" style="stop-color: var(--leather)" />
        <stop offset="1" style="stop-color: var(--leather-deep)" />
      </linearGradient>
      <linearGradient id="horizon-line" x1="0" y1="0" x2="1" y2="0">
        <stop offset="0.1" style="stop-color: var(--gold); stop-opacity: 0" />
        <stop offset="0.73" style="stop-color: var(--parchment)" />
        <stop offset="1" style="stop-color: var(--gold); stop-opacity: 0.35" />
      </linearGradient>
    </defs>
    <rect y={HORIZON} width={WIDTH} height={HEIGHT - HORIZON} fill="url(#night-ground)" />
    <rect y={HORIZON - 1} width={WIDTH} height={LINE_HEIGHT} fill="url(#horizon-line)" />
  </svg>
</div>

<style>
  .last-light,
  svg {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    pointer-events: none;
  }

  .glow {
    animation: breathe 9s ease-in-out infinite alternate;
  }

  @keyframes breathe {
    from {
      opacity: 0.78;
    }
    to {
      opacity: 1;
    }
  }
</style>
