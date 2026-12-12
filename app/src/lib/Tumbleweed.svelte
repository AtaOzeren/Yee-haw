<script lang="ts">
  interface Props {
    label: string;
  }

  let { label }: Props = $props();
</script>

<!-- Shown while a request runs: a tumbleweed rolls along the bottom of the board. -->
<div class="trail" role="status">
  <svg class="weed" width="26" height="26" viewBox="0 0 32 32" aria-hidden="true">
    <g fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round">
      <ellipse cx="16" cy="16" rx="13" ry="12" />
      <ellipse cx="16" cy="16" rx="12" ry="7" transform="rotate(35 16 16)" />
      <ellipse cx="16" cy="16" rx="12" ry="7" transform="rotate(-40 16 16)" />
      <ellipse cx="16" cy="16" rx="7" ry="11" transform="rotate(10 16 16)" />
      <path d="M6 12c4 2 7 1 10 5s7 5 10 3M9 24c2-5 6-7 9-12s5-6 6-7" />
    </g>
  </svg>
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

  .weed {
    position: absolute;
    left: 0;
    bottom: 3px;
    color: #a88a5c;
    animation:
      roll 2.6s linear infinite,
      bounce 0.65s ease-in-out infinite alternate;
  }

  @keyframes roll {
    from {
      transform: translateX(-30px) rotate(0deg);
    }
    to {
      transform: translateX(360px) rotate(900deg);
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
