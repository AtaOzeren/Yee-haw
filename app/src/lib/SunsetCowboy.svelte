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
      <!-- A puff of dust, fading out at its edges -->
      <radialGradient id="sunset-dust">
        <stop offset="0" style="stop-color: var(--sand); stop-opacity: 0.3" />
        <stop offset="1" style="stop-color: var(--sand); stop-opacity: 0" />
      </radialGradient>
      <!-- The cowboy, drawn once and painted twice below. He faces the viewer; a part both sides
           share is drawn on his right (the viewer's left) and mirrored across his middle, x = 120. -->
      <g id="sunset-cowboy">
        <!-- Hat: a creased crown over a brim that curls up at both sides -->
        <path d="M107.5 114C107 105.5 108.2 97.5 111 94C112.8 91.8 115.5 92.6 117.4 94.2C118.6 95.2 121.4 95.2 122.6 94.2C124.5 92.6 127.2 91.8 129 94C131.8 97.5 133 105.5 132.5 114Z" />
        <path d="M96 107C99 111.3 107 112.8 120 112.8S141 111.3 144 107C144.8 110.8 143 114.3 139 116C133.5 118.3 127 119 120 119S106.5 118.3 101 116C97 114.3 95.2 110.8 96 107Z" />
        <!-- Head, ears and neck -->
        <path d="M112.6 116C112.3 121.5 113.6 126 116.3 128.3C118.3 129.9 121.7 129.9 123.7 128.3C126.4 126 127.7 121.5 127.4 116Z" />
        <path d="M112.9 118.4C111 118.3 110.4 119.6 110.7 121C111 122.4 111.8 123.4 113.2 123.5ZM127.1 118.4C129 118.3 129.6 119.6 129.3 121C129 122.4 128.2 123.4 126.8 123.5Z" />
        <path d="M115.4 126H124.6L125.6 133H114.4Z" />
        <!-- The tail of his bandana, caught by the wind -->
        <path d="M124.6 129.4C127.4 129.2 130.2 128.2 133 126.6C132 128.2 131.8 129.4 132.6 130.8C130 131.4 127.6 132.2 125.4 133.2Z" />
        <!-- Broad shoulders and a chest that narrows to the belt -->
        <path d="M114.5 131H125.5C130 133.2 136.5 134 140.5 135.8C143.2 137 144.4 139.6 144.2 142.6L143.4 148C140.6 150.6 139 153.5 138.2 157.5C137 164 134.6 171 133.6 177.5V179H106.4V177.5C105.4 171 103 164 101.8 157.5C101 153.5 99.4 150.6 96.6 148L95.8 142.6C95.6 139.6 96.8 137 99.5 135.8C103.5 134 110 133.2 114.5 131Z" />
        <!-- Arms hanging away from the body, with a shirt cuff at each wrist -->
        <path id="sunset-cowboy-arm" d="M95.6 139.5C93.8 143.5 92.4 148 91.6 152.5C90.6 157.5 89.6 162 89 166.5C88.2 172.5 87.8 178 87.8 181.6L87.1 185.8H93.4L92.9 181.6C93.1 178 93.8 173 95.4 167.5C96.6 163.5 97.8 160 98.8 156.5C99.8 153.5 100.8 151 101.2 148.5Z" />
        <use href="#sunset-cowboy-arm" transform="matrix(-1 0 0 1 240 0)" />
        <!-- Legs in bootcut jeans, over boots with their toes turned out -->
        <g id="sunset-cowboy-leg">
          <path d="M106.4 176H120V190C118.4 196.5 116.4 206 114.8 214C113.8 219 113.3 224 113.1 230C113 236 113.3 241.5 113.8 247.5H102.6C103 241.5 103.4 236 103.3 230C103.2 224 102.9 217 102.8 210C102.7 200 103.4 190 104.6 184C105 181 105.8 178.5 106.4 176Z" />
          <path d="M103 245.5H113.6C114 249 114.1 252 113.8 254.6L113.6 258.6H98.2C96.4 258.6 95.8 257.2 96.8 256.2C98.6 254.6 101 253.6 101.8 251Z" />
        </g>
        <use href="#sunset-cowboy-leg" transform="matrix(-1 0 0 1 240 0)" />
        <!-- His right hand hangs open by the holster: fingers together, the thumb apart -->
        <path d="M87.6 185.4C87 187.8 86.8 190.4 87 193C87.2 195.6 87.8 198 88.8 199.8C89.6 201.2 91.2 201.6 92.2 200.8C92.9 200.2 93 199.2 92.8 198.2C92.6 196.6 92.6 195 92.8 193.6L93 192.6C93.8 193.6 94.6 194.6 95.2 195C95.9 195.4 96.4 194.8 96.1 194C95.4 192.2 94.4 190 93.4 188.2L92.8 185.4Z" />
        <!-- Gun belt slung low on his right hip, the holster tied along the thigh, the grip above it -->
        <path d="M106.6 176.6L133.6 175.8L133.8 179.2L105.6 184.4L104.8 181.4Z" />
        <path d="M104.4 186H101.2C100.6 190 100.3 197 100.4 203.6C100.5 206.4 101.2 207.8 102.2 207.8C103 207.8 103.4 206.8 103.6 205.4Z" />
        <path d="M104 186.4C103.8 184.2 103 182.2 101.8 181.2C100.8 180.4 99.6 180.8 99.5 182C99.4 183.6 100.4 185.2 101.4 186.4Z" />
        <!-- His left fist holds a coiled lariat: three loops of rope and the loose end below them.
             Each loop is a ring cut out of an oval, so the rim light traces both of its edges. -->
        <path d="M147.2 185.4H152.4C153.3 187.4 153.7 189.8 153.5 192C153.3 194.1 152 195.4 150.2 195.4C148.2 195.4 146.8 194.3 146.4 192.4C146 190.4 146.4 187.6 147.2 185.4Z" />
        <g fill-rule="evenodd">
          <path d="M145.2 204.6a6.2 11.6 0 1 0 12.4 0a6.2 11.6 0 1 0-12.4 0ZM146.35 204.6a5.05 10.45 0 1 0 10.1 0a5.05 10.45 0 1 0-10.1 0Z" />
          <path d="M148 204.2a5.6 11 0 1 0 11.2 0a5.6 11 0 1 0-11.2 0ZM149.15 204.2a4.45 9.85 0 1 0 8.9 0a4.45 9.85 0 1 0-8.9 0Z" />
          <path d="M144.6 203.8a5 10.4 0 1 0 10 0a5 10.4 0 1 0-10 0ZM145.75 203.8a3.85 9.25 0 1 0 7.7 0a3.85 9.25 0 1 0-7.7 0Z" />
        </g>
        <path d="M148.4 194.6C147.6 200 147.2 206 147.6 212C147.9 216.5 148.8 220.5 149.6 223.6L148.6 224.2C147.6 221 146.7 216.8 146.4 212.2C146 206 146.4 200 147.2 194.4Z" />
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

    <!-- Dust kicked up beside his boots -->
    <g fill="url(#sunset-dust)">
      <ellipse cx="141" cy="247.4" rx="8" ry="2.6" />
      <ellipse cx="196" cy="248" rx="7" ry="2.3" />
      <ellipse cx="168" cy="250.4" rx="5" ry="1.6" />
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
