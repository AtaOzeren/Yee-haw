<script lang="ts">
  // A backlit cowboy against a desert sunset, painted into the bottom-right corner of the app
  // window's board. Purely decorative: it never takes clicks and hides from screen readers.
</script>

<div class="scene" aria-hidden="true">
  <svg viewBox="0 0 260 260" preserveAspectRatio="xMaxYMax meet">
    <defs>
      <radialGradient id="sunset-sky" cx="168" cy="166" r="150" gradientUnits="userSpaceOnUse">
        <stop offset="0" stop-color="#ffe2a0" />
        <stop offset="0.28" stop-color="#f6b46a" />
        <stop offset="0.55" stop-color="#d97757" stop-opacity="0.85" />
        <stop offset="0.8" stop-color="#9a3324" stop-opacity="0.45" />
        <stop offset="1" stop-color="#5a2a1c" stop-opacity="0" />
      </radialGradient>
      <radialGradient id="sunset-halo" cx="168" cy="158" r="92" gradientUnits="userSpaceOnUse">
        <stop offset="0" stop-color="#fff1c4" stop-opacity="0.95" />
        <stop offset="0.45" stop-color="#ffcf7a" stop-opacity="0.55" />
        <stop offset="1" stop-color="#f6a35e" stop-opacity="0" />
      </radialGradient>
      <radialGradient id="sunset-sun" cx="168" cy="158" r="48" gradientUnits="userSpaceOnUse">
        <stop offset="0" stop-color="#fff6d8" />
        <stop offset="0.6" stop-color="#ffd585" />
        <stop offset="1" stop-color="#f4a660" />
      </radialGradient>
      <!-- The cowboy, drawn once and painted twice below -->
      <g id="sunset-cowboy">
        <path d="M115 137c-9 1-16 3-19 8-3 7-3 18-2 31-1 12-3 23-6 34l17 2 4-24h22l4 24 17-2c-3-11-5-22-6-34 1-13 1-24-2-31-3-5-10-7-19-8Z" />
        <path d="M96.5 145c-5.5 11-7.5 25-6.5 39 0 4 2 7 5 7 2.5-1 2.5-4 2-7 0-13 2-25 5-34Z" />
        <path d="M143.5 145c6.5 7 10.5 17 8.5 27-1 4-4 6-7 5-1-5 1-13-5-25Z" />
        <path d="M144 176l6-1 2 21c0 3-4 4-6 2Z" />
        <!-- Trousers: joined at the hips, the sky shows only between the legs below -->
        <path d="M108 185h24l-1 17 3.5 50h-10l-3.5-48h-2l-3.5 48h-10l3.5-50Z" />
        <path d="M104 249h12l1 8 1 4H99c-1.5-3 .5-6 5-8Z" />
        <path d="M124 249h12l2 4c5 2 6 5 4 8h-19l.5-4Z" />
        <path d="M115 132h10l2 8-7 6-7-6Z" />
        <path d="M111.5 121c0 7 3 12 8.5 13 5.5-1 8.5-6 8.5-13Z" />
        <path d="M106 115c-1-10 1-18 5-21.5 3-2.5 6 2 9 2s6-4.5 9-2c4 3.5 6 11.5 5 21.5Z" />
        <path d="M89 113c4 5 17 7 31 7s27-2 31-7c1 4-5 10-31 11-26-1-32-7-31-11Z" />
        <ellipse cx="98" cy="181" rx="6" ry="8" fill="none" stroke="#140b06" stroke-width="2.2" />
        <!-- Spur rowels -->
        <g stroke="#140b06" stroke-width="1.1">
          <circle cx="119" cy="255.5" r="1.6" />
          <path d="M119 252.5v6M116 255.5h6" />
        </g>
      </g>
    </defs>

    <rect class="sky" width="260" height="260" fill="url(#sunset-sky)" />
    <!-- The warm light around the sun breathes slowly -->
    <circle class="halo" cx="168" cy="158" r="92" fill="url(#sunset-halo)" />
    <circle cx="168" cy="158" r="46" fill="url(#sunset-sun)" />

    <!-- Vultures circling far off -->
    <g class="vultures" fill="none" stroke="#3a2418" stroke-width="1.4" stroke-linecap="round">
      <path d="M86 84q4-4 8 0q4-4 8 0" />
      <path d="M108 70q3-3 6 0q3-3 6 0" />
      <path d="M62 102q2.5-2.5 5 0q2.5-2.5 5 0" />
    </g>

    <!-- Distant buttes and mesas -->
    <path
      d="M0 216h14l4-14 10-2 3-9h18l4 9 6 2 4 14h54l5-16 6-3 2-6h17l2 6 5 3 6 16h100v16H0Z"
      fill="#8a4a2c"
      opacity="0.85"
    />
    <!-- Nearer hills -->
    <path d="M0 224c40-9 82-3 122-7s92 6 138-3v30H0Z" fill="#4e2c1b" />
    <!-- Foreground ground with scrub -->
    <path
      d="M0 238c30-7 62 2 100-3s78 4 120-2c16-2 30 0 40-1v28H0Z"
      fill="#1d120b"
    />
    <g fill="#1d120b">
      <path d="M70 236l3-7 2 6 2-9 2 9 3-6 1 8Z" />
      <path d="M214 235l2-6 2 5 2-8 2 8 2-5 1 7Z" />
      <ellipse cx="88" cy="238" rx="7" ry="3" />
      <ellipse cx="236" cy="236" rx="5" ry="2.4" />
    </g>

    <!-- Saguaro on the left -->
    <g fill="#1d120b">
      <path d="M33 240V178a6 6 0 0 1 12 0v62Z" />
      <path d="M33 212h-7a5 5 0 0 1-5-5v-15a3.5 3.5 0 0 1 7 0v11h5Z" />
      <path d="M45 202h6v-14a3.5 3.5 0 0 1 7 0v12a5 5 0 0 1-5 5h-8Z" />
    </g>

    <!-- His long shadow, thrown toward the viewer -->
    <path d="M151 248l-34 12h86l-16-12Z" fill="#000" opacity="0.32" />

    <!-- Backlit: a warm rim first, the black figure over it, so only the outer edge glows -->
    <use
      href="#sunset-cowboy"
      transform="translate(60 14) scale(0.9)"
      fill="none"
      stroke="#f6b46a"
      stroke-width="2"
      stroke-opacity="0.55"
      stroke-linejoin="round"
    />
    <use href="#sunset-cowboy" transform="translate(60 14) scale(0.9)" fill="#140b06" />

    <!-- Dust kicked up around his boots -->
    <g fill="#e3cfa8" opacity="0.28">
      <circle cx="152" cy="246" r="3" />
      <circle cx="186" cy="247" r="2.4" />
      <circle cx="160" cy="250" r="1.8" />
    </g>
  </svg>
</div>

<style>
  /* Fades softly into the canyon toward the board's middle; fullest around the sun. */
  .scene {
    width: clamp(240px, 46vw, 430px);
    aspect-ratio: 1;
    pointer-events: none;
    -webkit-mask-image: radial-gradient(
      ellipse 80% 88% at 70% 68%,
      #000 36%,
      rgba(0, 0, 0, 0.75) 52%,
      rgba(0, 0, 0, 0.3) 68%,
      transparent 84%
    );
    mask-image: radial-gradient(
      ellipse 80% 88% at 70% 68%,
      #000 36%,
      rgba(0, 0, 0, 0.75) 52%,
      rgba(0, 0, 0, 0.3) 68%,
      transparent 84%
    );
  }

  svg {
    width: 100%;
    height: 100%;
    display: block;
  }

  /* Slow, small movements only: the light breathes, the sky warms and cools, the birds drift. */
  .halo {
    transform-box: view-box;
    transform-origin: 168px 158px;
    animation: breathe 5.5s ease-in-out infinite alternate;
  }

  .sky {
    animation: glow 8s ease-in-out infinite alternate;
  }

  .vultures {
    animation: drift 11s ease-in-out infinite alternate;
  }

  @keyframes breathe {
    from {
      transform: scale(0.92);
      opacity: 0.7;
    }
    to {
      transform: scale(1.08);
      opacity: 1;
    }
  }

  @keyframes glow {
    from {
      opacity: 0.85;
    }
    to {
      opacity: 1;
    }
  }

  @keyframes drift {
    from {
      transform: translate(-5px, 1px);
    }
    to {
      transform: translate(6px, -2px);
    }
  }
</style>
