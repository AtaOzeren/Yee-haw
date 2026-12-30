<script lang="ts">
  import type { Board, ServiceState } from "./api";
  import { tabAfterKey, wordsOf, type ServiceName } from "./services";

  interface Props {
    /** Null while the board is being read. */
    board: Board | null;
    tabs: ServiceName[];
    selected: ServiceName;
    onselect: (service: ServiceName) => void;
  }

  let { board, tabs, selected, onselect }: Props = $props();

  const buttons: Partial<Record<ServiceName, HTMLButtonElement>> = $state({});

  /** Who rides with the service now, or how far its setup is. */
  function riderOf(state: ServiceState | undefined): string {
    switch (state?.kind) {
      case undefined:
        return " ";
      case "ready":
        return `★ ${state.accounts.find((account) => account.active)?.name ?? "nobody"}`;
      case "absent":
        return "not in town";
      case "unreadable":
        return "in trouble";
      default:
        return "not set up";
    }
  }

  function onkeydown(event: KeyboardEvent): void {
    const next = tabAfterKey(event.key, { tabs, selected });
    if (!next) return;
    event.preventDefault();
    onselect(next);
    buttons[next]?.focus();
  }
</script>

<div class="tabs" role="tablist" aria-label="Services" tabindex="-1" {onkeydown}>
  {#each tabs as service (service)}
    <button
      bind:this={buttons[service]}
      id="tab-{service}"
      class="tab"
      role="tab"
      aria-selected={service === selected}
      aria-controls="board"
      tabindex={service === selected ? 0 : -1}
      onclick={() => onselect(service)}
    >
      <span class="display">{wordsOf(service).tab}</span>
      <span class="rider typewriter">{riderOf(board?.[service])}</span>
    </button>
  {/each}
</div>

<style>
  /* Two leather straps under the title bar; the open one is lit by the sunset. */
  .tabs {
    flex: none;
    /* Keeps the posters in place while the board is being read. */
    min-height: 50px;
    display: flex;
    justify-content: center;
    gap: 10px;
    padding: 10px 16px 0;
    outline: none;
  }

  .tab {
    flex: 0 1 230px;
    min-width: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 1px;
    padding: 7px 14px 6px;
    color: var(--sand);
    background:
      var(--grain),
      linear-gradient(to bottom, var(--leather-light), var(--leather));
    border-radius: 5px;
    box-shadow:
      inset 0 0 0 1px var(--saddle),
      0 2px 5px rgba(0, 0, 0, 0.4);
    transition:
      color 140ms ease,
      box-shadow 140ms ease;
  }

  .tab .display {
    font-size: 15px;
  }

  .rider {
    max-width: 100%;
    font-size: 11px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: pre;
  }

  .tab:hover {
    color: var(--parchment);
  }

  .tab[aria-selected="true"] {
    color: var(--gold);
    box-shadow:
      inset 0 0 0 1px var(--orange-deep),
      inset 0 -3px 0 var(--orange),
      0 2px 5px rgba(0, 0, 0, 0.4);
  }

  .tab[aria-selected="true"] .rider {
    color: var(--parchment);
  }
</style>
