<script lang="ts" module>
  export type CardIconName = "sunrise" | "letter" | "new-rider" | "newspaper" | "signpost";
</script>

<script lang="ts">
  // The pictures on the menu's cards, drawn on a 32×32 grid in a single color (currentColor).
  interface Props {
    icon: CardIconName;
  }

  let { icon }: Props = $props();
</script>

<svg width="32" height="32" viewBox="0 0 32 32" fill="currentColor" aria-hidden="true">
  {#if icon === "sunrise"}
    <path d="M7.5 22a8.5 8.5 0 0 1 17 0Z" />
    <path d="M2 24h28v2.8H2Z" />
    <path
      d="M16 4.5v5M6.3 8.8l3.2 3.5M25.7 8.8l-3.2 3.5M2.6 17.6l4 1.4M29.4 17.6l-4 1.4"
      fill="none"
      stroke="currentColor"
      stroke-width="2.6"
      stroke-linecap="round"
    />
  {:else if icon === "letter"}
    <path
      fill-rule="evenodd"
      d="M3 7h26v18H3ZM6.4 9.4 16 16.8l9.6-7.4ZM5.4 11.8v10.8h21.2V11.8L16 19.9Z"
    />
  {:else if icon === "new-rider"}
    <!-- The account icons' hat, a little lower, with a plus beside it -->
    <g transform="translate(-1.5 5.5) scale(0.94)">
      <path
        d="M9.3 16.4C9.4 13.6 10.2 10.1 12 9c1.3-.9 2.4 1.2 4 1.2s2.7-2.1 4-1.2c1.8 1.1 2.6 4.6 2.7 7.4Z"
      />
      <path d="M9.25 18h13.5l.05 3.8H9.2Z" />
      <path
        d="M2 18.2c2.6 2.4 7 3.4 14 3.4s11.4-1 14-3.4c-.4 3.6-5 6.4-14 6.4S2.4 21.8 2 18.2Z"
      />
    </g>
    <path d="M24 2.5h3.2v4h4v3.2h-4v4H24v-4h-4V6.5h4Z" />
  {:else if icon === "newspaper"}
    <path
      fill-rule="evenodd"
      d="M4 5h20v22H7a3 3 0 0 1-3-3ZM7 8.5v3.4h14V8.5Zm0 6v6.2h6.2v-6.2Zm8.6 0v2H21v-2Zm0 4.2v2H21v-2ZM7 23.2V25h14v-1.8Z"
    />
    <path d="M25.6 10H29v14a3 3 0 0 1-3.4 3Z" />
  {:else}
    <path
      d="M14.4 3h3.2v3.2H25l4.4 4.3-4.4 4.3h-7.4V29h-3.2V14.8H5V6.2h9.4Z"
    />
  {/if}
</svg>
