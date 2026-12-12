<script lang="ts">
  import type { Snippet } from "svelte";
  import { tornEdge } from "./looks";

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

<div class="veil">
  <!-- The shadow is a filter on this wrapper, so it follows the torn edge. -->
  <div class="shadow" {role} aria-modal="true" aria-labelledby={labelledby}>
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
    animation: fade 160ms ease;
  }

  @keyframes fade {
    from {
      opacity: 0;
    }
  }

  .shadow {
    filter: drop-shadow(0 6px 8px rgba(0, 0, 0, 0.6));
    animation: settle 220ms cubic-bezier(0.22, 1, 0.36, 1);
  }

  @keyframes settle {
    from {
      transform: translateY(-8px) scale(0.97);
    }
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
