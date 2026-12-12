<script lang="ts">
  import { onMount } from "svelte";
  import About from "./lib/About.svelte";
  import {
    api,
    asCommandError,
    onRefreshNeeded,
    type Account,
    type BoardMode,
    type ColorName,
    type IconName,
    type PanelState,
    type Sessions,
  } from "./lib/api";
  import AvatarIcon from "./lib/AvatarIcon.svelte";
  import Footer from "./lib/Footer.svelte";
  import FreshSetup from "./lib/FreshSetup.svelte";
  import ImportSetup from "./lib/ImportSetup.svelte";
  import EditAccount from "./lib/EditAccount.svelte";
  import PosterBoard from "./lib/PosterBoard.svelte";
  import SessionsQuestion from "./lib/SessionsQuestion.svelte";
  import Tumbleweed from "./lib/Tumbleweed.svelte";

  interface Props {
    mode: BoardMode;
  }

  let { mode }: Props = $props();

  /** How long the star stamp and dust play before the panel steps aside for Claude. */
  const STAMP_PAUSE_MS = 750;

  /** A request the backend may refuse while Claude Code sessions run; it is then retried. */
  interface Action {
    label: string;
    request: (sessions: Sessions) => Promise<void>;
  }

  let panel = $state<PanelState | null>(null);
  let busy = $state<string | null>(null);
  let failure = $state<string | null>(null);
  let refused = $state<(Action & { count: number }) | null>(null);
  /** The account being edited, and the name and look chosen so far. */
  let editing = $state<{ account: Account; name: string; icon: IconName; color: ColorName } | null>(
    null,
  );
  let showingAbout = $state(false);
  let stampedCommand = $state<string | null>(null);
  /** Changes each time the panel opens, so the posters are pinned up again. */
  let openings = $state(0);

  const activeName = $derived(
    panel?.kind === "ready" ? panel.accounts.find((account) => account.active)?.name : undefined,
  );

  async function refresh(): Promise<void> {
    // A running request refreshes when it ends.
    if (busy) return;
    try {
      panel = await api.panelState();
    } catch (error) {
      const problem = asCommandError(error);
      failure = problem.kind === "failed" ? problem.message : String(problem.count);
    }
  }

  async function perform(action: Action, sessions: Sessions = "refuse"): Promise<void> {
    busy = action.label;
    failure = null;
    refused = null;
    try {
      await action.request(sessions);
    } catch (error) {
      const problem = asCommandError(error);
      if (problem.kind === "claudeCodeRunning") {
        refused = { ...action, count: problem.count };
      } else {
        failure = problem.message;
      }
    } finally {
      busy = null;
      await refresh();
    }
  }

  function switchTo(account: Account): void {
    void perform({
      label: `Saddling up as ${account.name}…`,
      request: async (sessions) => {
        const result = await api.switchAccount(account.command, sessions);
        stampedCommand = account.command;
        if (result.relaunchError) {
          failure = `Ridin' as ${result.account}, but Claude Desktop did not start (${result.relaunchError}). Open it yourself.`;
          return;
        }
        // The panel steps aside for Claude; the app window stays where the user put it.
        if (mode === "panel") setTimeout(() => void api.hidePanel(), STAMP_PAUSE_MS);
      },
    });
  }

  function startEditing(account: Account): void {
    editing = { account, name: account.name, icon: account.icon, color: account.color };
  }

  function saveEdit(): void {
    if (!editing) return;
    const { account, icon, color } = editing;
    const name = editing.name.trim();
    editing = null;
    const unchanged = name === account.name && icon === account.icon && color === account.color;
    if (unchanged) return;
    void perform({
      label: "Repainting the poster…",
      request: () => api.editAccount({ command: account.command, name, icon, color }),
    });
  }

  /** Escape closes whatever is on top: a dialog first, then the panel itself. */
  function onEscape(event: KeyboardEvent): void {
    if (event.key !== "Escape") return;
    if (editing) editing = null;
    else if (showingAbout) showingAbout = false;
    else if (refused) refused = null;
    else if (mode === "panel") void api.hidePanel();
  }

  function onPanelEvent(): void {
    stampedCommand = null;
    openings += 1;
    void refresh();
  }

  onMount(() => {
    let stopListening: (() => void) | undefined;
    void onRefreshNeeded(onPanelEvent).then((unlisten) => (stopListening = unlisten));
    void refresh();
    return () => stopListening?.();
  });
</script>

<svelte:window onkeydown={onEscape} />

<main class="board-frame" class:window={mode === "window"}>
  <!-- In the app window the header doubles as the title bar: drag it to move the window. -->
  <header data-tauri-drag-region>
    <span class="brand" data-tauri-drag-region>
      <span class="hat" aria-hidden="true"><AvatarIcon icon="hat" size={24} /></span>
      <span class="display title">Yee-haw</span>
    </span>
    {#if activeName}
      <span class="riding typewriter" data-tauri-drag-region>Ridin' as <strong>{activeName}</strong></span>
    {/if}
  </header>

  {#if failure}
    <div class="failure" role="alert">
      <span class="display">Trouble in town</span>
      <p class="typewriter">{failure}</p>
      <button aria-label="Dismiss" onclick={() => (failure = null)}>×</button>
    </div>
  {/if}

  <section class="board">
    {#if panel === null}
      <p class="loading typewriter">Riding in…</p>
    {:else if panel.kind === "fresh"}
      <FreshSetup
        claudeCodeEmail={panel.claudeCodeEmail}
        disabled={busy !== null}
        onsubmit={(name) => perform({ label: "Setting up camp…", request: () => api.initAccount(name) })}
      />
    {:else if panel.kind === "legacyFound"}
      <ImportSetup
        setup={panel}
        disabled={busy !== null}
        onsubmit={(answers) =>
          perform({
            label: "Rounding up your riders…",
            request: (sessions) => api.importSetup({ ...answers, sessions }),
          })}
      />
    {:else}
      {#key openings}
        <PosterBoard
          accounts={panel.accounts}
          disabled={busy !== null}
          {stampedCommand}
          onswitch={switchTo}
          onadd={(name) => perform({ label: "Posting a new bounty…", request: () => api.addAccount(name) })}
          onedit={startEditing}
          onremove={(account) =>
            perform({ label: "Running 'em out of town…", request: () => api.removeAccount(account.command) })}
        />
      {/key}
    {/if}
  </section>

  {#if busy}
    <Tumbleweed label={busy} />
  {/if}

  <Footer onabout={() => (showingAbout = true)} />

  {#if refused}
    {@const retry = refused}
    <SessionsQuestion
      count={retry.count}
      onconfirm={() => perform(retry, "allow")}
      oncancel={() => (refused = null)}
    />
  {/if}
  {#if editing}
    <EditAccount
      account={editing.account}
      bind:name={editing.name}
      bind:icon={editing.icon}
      bind:color={editing.color}
      onsave={saveEdit}
      oncancel={() => (editing = null)}
    />
  {/if}
  {#if showingAbout}
    <About onclose={() => (showingAbout = false)} />
  {/if}
</main>

<style>
  .board-frame {
    position: relative;
    box-sizing: border-box;
    height: 100%;
    display: flex;
    flex-direction: column;
    border-radius: var(--panel-radius);
    overflow: hidden;
    border: 1px solid #1a100a;
    background-color: var(--plank);
    background-image:
      var(--grain),
      repeating-linear-gradient(
        90deg,
        rgba(0, 0, 0, 0.42) 0 1.5px,
        rgba(255, 255, 255, 0.04) 1.5px 2.5px,
        transparent 2.5px 85px
      ),
      linear-gradient(90deg, #4f311f, #45291a 30%, #533421 55%, #46291a 80%, #4d301e);
  }

  /* The app window has native corners, and its traffic lights sit over the header's left end. */
  .window {
    border: none;
    border-radius: 0;
  }

  .window header {
    padding: 14px 18px 12px 84px;
  }

  .window .board {
    padding: 22px 24px 26px;
  }

  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 9px 14px 8px;
    background:
      var(--grain),
      linear-gradient(to bottom, var(--leather-light), var(--leather));
    box-shadow: 0 2px 6px rgba(0, 0, 0, 0.45);
    z-index: 1;
  }

  .brand {
    display: flex;
    align-items: center;
    gap: 7px;
  }

  .hat {
    display: flex;
    color: var(--orange);
  }

  .title {
    font-size: 21px;
    color: var(--orange);
    letter-spacing: 0.05em;
    text-shadow:
      0 1px 0 #1a100a,
      0 -1px 0 rgba(255, 255, 255, 0.08);
  }

  .riding {
    font-size: 11px;
    color: var(--sand);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .riding strong {
    color: var(--parchment);
  }

  .failure {
    position: relative;
    margin: 10px 12px 0;
    padding: 8px 30px 8px 10px;
    color: var(--parchment);
    background: var(--brick);
    border-radius: 3px;
    box-shadow: 0 3px 8px rgba(0, 0, 0, 0.45);
    user-select: text;
    -webkit-user-select: text;
  }

  .failure .display {
    font-size: 13px;
  }

  .failure p {
    margin: 3px 0 0;
    font-size: 11px;
  }

  .failure button {
    position: absolute;
    top: 6px;
    right: 9px;
    font-size: 16px;
  }

  .board {
    flex: 1;
    overflow-y: auto;
    padding: 16px 14px 18px;
  }

  .loading {
    margin: 40px 0;
    text-align: center;
    color: var(--sand);
  }
</style>
