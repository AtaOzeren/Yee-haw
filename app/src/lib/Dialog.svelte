<script lang="ts">
  import type { Snippet } from "svelte";

  // The dimmed backdrop every pop-up sits on; the card itself belongs to each dialog.
  interface Props {
    children: Snippet;
  }

  let { children }: Props = $props();
</script>

<div class="veil">
  {@render children()}
</div>

<style>
  .veil {
    position: absolute;
    inset: 0;
    z-index: 5;
    display: grid;
    place-items: center;
    background: rgba(20, 12, 8, 0.6);
    animation: fade 160ms ease;
  }

  @keyframes fade {
    from {
      opacity: 0;
    }
  }
</style>
