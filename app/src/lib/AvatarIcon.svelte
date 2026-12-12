<script lang="ts">
  // Yee-haw's own western icons, drawn on a 32×32 grid in a single color (currentColor).
  import type { IconName } from "./api";

  interface Props {
    icon: IconName;
    size?: number;
  }

  let { icon, size = 32 }: Props = $props();
</script>

<svg
  width={size}
  height={size}
  viewBox="0 0 32 32"
  fill="currentColor"
  aria-hidden="true"
  focusable="false"
>
  {#if icon === "hat"}
    <path
      d="M9.3 16.4C9.4 13.6 10.2 10.1 12 9c1.3-.9 2.4 1.2 4 1.2s2.7-2.1 4-1.2c1.8 1.1 2.6 4.6 2.7 7.4Z"
    />
    <path d="M9.25 18h13.5l.05 3.8H9.2Z" />
    <path
      d="M2 18.2c2.6 2.4 7 3.4 14 3.4s11.4-1 14-3.4c-.4 3.6-5 6.4-14 6.4S2.4 21.8 2 18.2Z"
    />
  {:else if icon === "boot"}
    <path
      fill-rule="evenodd"
      d="M8 4h3l1.5 2L14 4h3v12.5c.4 3.1 1.4 3.6 4 4.1l5.6 1.4c3 .9 2.2 3.4 2.2 3.4H14l-.6 2.6H8.6l-.4-4C7.4 14 8 4 8 4Zm4.5 4.8 2 2.4-2 2.4-2-2.4Z"
    />
    <path fill-rule="evenodd" d="M4.3 22.4a2.2 2.2 0 1 0 0 4.4 2.2 2.2 0 0 0 0-4.4Zm0 1.4a.8.8 0 1 1 0 1.6.8.8 0 0 1 0-1.6Z" />
    <path d="M6.2 24.1h2.3v1H6.2Z" />
  {:else if icon === "cactus"}
    <path d="M13 28V7a3 3 0 0 1 6 0v21Z" />
    <path
      d="M15 19.5h-4q-2.5 0-2.5-2.5v-4.5"
      fill="none"
      stroke="currentColor"
      stroke-width="4"
      stroke-linecap="round"
      stroke-linejoin="round"
    />
    <path
      d="M17 15.5h4q2.5 0 2.5-2.5V9"
      fill="none"
      stroke="currentColor"
      stroke-width="4"
      stroke-linecap="round"
      stroke-linejoin="round"
    />
    <path d="M5 27h22v2H5Z" />
  {:else if icon === "horseshoe"}
    <path
      fill-rule="evenodd"
      d="M6.5 5h5v10a4.5 4.5 0 0 0 9 0V5h5v10a9.5 9.5 0 0 1-19 0Zm2.5 2.1a.9.9 0 1 0 0 1.8.9.9 0 0 0 0-1.8Zm0 4a.9.9 0 1 0 0 1.8.9.9 0 0 0 0-1.8Zm14-4a.9.9 0 1 0 0 1.8.9.9 0 0 0 0-1.8Zm0 4a.9.9 0 1 0 0 1.8.9.9 0 0 0 0-1.8ZM11.05 19.05a.9.9 0 1 0 0 1.8.9.9 0 0 0 0-1.8Zm9.9 0a.9.9 0 1 0 0 1.8.9.9 0 0 0 0-1.8Z"
    />
    <path d="M5.6 3.6h6.8v2.2H5.6Zm14 0h6.8v2.2h-6.8Z" />
  {:else}
    <circle cx="16" cy="16" r="11.5" fill="none" stroke="currentColor" stroke-width="3" />
    <circle cx="16" cy="16" r="3.4" />
    <path
      d="M19 16h7.5M16 19v7.5M13 16H5.5M16 13V5.5m2.1 12.6 5.3 5.3m-9.5-5.3-5.3 5.3m5.3-9.5L8.6 8.6m9.5 5.3 5.3-5.3"
      fill="none"
      stroke="currentColor"
      stroke-width="2"
      stroke-linecap="round"
    />
  {/if}
</svg>
