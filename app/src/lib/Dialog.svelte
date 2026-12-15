<script lang="ts">
  import type { Snippet } from "svelte";
  import { tornEdge } from "./looks";
  import { hangUp, takeDown, veil } from "./motion";

  // Every pop-up of the board: a torn poster on a dimmed backdrop. Each dialog brings only its
  // content; a form inside lays its fields out like the poster's own content.
  interface Props {
    /** The id of the heading that names the pop-up; it also decides how the paper is torn. */
    labelledby: string;
    /** "alertdialog" for a question that must be answered before going on. */
    role?: "dialog" | "alertdialog";
    width?: number;
    children: Snippet;
  }

  let { labelledby, role = "dialog", width = 260, children }: Props = $props();
</script>

<!-- The transitions are global: they play when the board opens or closes the pop-up. -->
<div class="veil" transition:veil|global>
  <!-- The shadow is a filter on this wrapper, so it follows the torn edge. -->
  <div
    class="shadow"
    {role}
    aria-modal="true"
    aria-labelledby={labelledby}
    in:hangUp|global
    out:takeDown|global
  >
    <div class="card torn-paper" style:width="{width}px" style:clip-path={tornEdge(labelledby)}>
      {@render children()}
    </div>
  </div>
</div>

<style>
  .veil {
    position: absolute;
    inset: 0;
    z-index: 5;
    display: grid;
    place-items: center;
    background: rgba(20, 12, 8, 0.6);
  }

  .shadow {
    filter: drop-shadow(0 6px 8px rgba(0, 0, 0, 0.6));
  }

  .card {
    box-sizing: border-box;
    padding: 24px 20px 20px;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 10px;
    text-align: center;
  }

  .card > :global(form) {
    display: contents;
  }
</style>
