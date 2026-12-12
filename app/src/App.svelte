<script lang="ts">
  import { onMount } from "svelte";
  import About from "./lib/About.svelte";
  import {
    api,
    asCommandError,
    onRefreshNeeded,
    onRideRequested,
    type Account,
    type BoardState,
    type ColorName,
    type IconName,
    type Sessions,
  } from "./lib/api";
  import AvatarIcon from "./lib/AvatarIcon.svelte";
  import ConfirmSwitch from "./lib/ConfirmSwitch.svelte";
  import EditAccount from "./lib/EditAccount.svelte";
  import Footer from "./lib/Footer.svelte";
  import FreshSetup from "./lib/FreshSetup.svelte";
  import ImportSetup from "./lib/ImportSetup.svelte";
  import NewRiderDialog from "./lib/NewRiderDialog.svelte";
  import PosterBoard from "./lib/PosterBoard.svelte";
  import SessionsQuestion from "./lib/SessionsQuestion.svelte";
  import SunsetCowboy from "./lib/SunsetCowboy.svelte";
  import Tumbleweed from "./lib/Tumbleweed.svelte";

  /** Long enough for every poster of the opening line-up to be hung up and nailed. */
  const OPENING_MS = 2400;

  /** A request the backend may refuse while Claude Code sessions run; it is then retried. */
  interface Action {
    label: string;
    request: (sessions: Sessions) => Promise<void>;
  }

  let board = $state<BoardState | null>(null);
  let busy = $state<string | null>(null);
  let failure = $state<string | null>(null);
  let refused = $state<(Action & { count: number }) | null>(null);
  /** The account being edited, and the name and look chosen so far. */
  let editing = $state<{ account: Account; name: string; icon: IconName; color: ColorName } | null>(
    null,
  );
  let showingAbout = $state(false);
  let addingRider = $state(false);
  /** The account picked on the board or in the menu bar, waiting for "Ride". */
  let confirmingSwitch = $state<Account | null>(null);
  let stampedCommand = $state<string | null>(null);
  /** The posters are hung up one after another once, when the app starts. */
  let opening = $state(true);

  async function refresh(): Promise<void> {
    // A running request refreshes when it ends.
    if (busy) return;
    try {
      board = await api.boardState();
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

  function addRider(name: string): void {
    addingRider = false;
    void perform({ label: "Posting a new bounty…", request: () => api.addAccount(name) });
  }

  function switchTo(account: Account): void {
    confirmingSwitch = null;
    void perform({
      label: `Saddling up as ${account.name}…`,
      request: async (sessions) => {
        const result = await api.switchAccount(account.command, sessions);
        stampedCommand = account.command;
        if (result.relaunchError) {
          failure = `Ridin' as ${result.account}, but Claude Desktop did not start (${result.relaunchError}). Open it yourself.`;
        }
      },
    });
  }

  /** An account picked in the menu bar menu: ask before switching, unless it is already in use. */
  async function askToRide(command: string): Promise<void> {
    await refresh();
    if (board?.kind !== "ready") return;
    const account = board.accounts.find((candidate) => candidate.command === command);
    if (account && !account.active) confirmingSwitch = account;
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

  /** Escape closes whatever dialog is on top. */
  function onEscape(event: KeyboardEvent): void {
    if (event.key !== "Escape") return;
    if (editing) editing = null;
    else if (confirmingSwitch) confirmingSwitch = null;
    else if (addingRider) addingRider = false;
    else if (showingAbout) showingAbout = false;
    else if (refused) refused = null;
  }

  function onShownOrChanged(): void {
    stampedCommand = null;
    void refresh();
  }

  onMount(() => {
    const unlisteners = [onRefreshNeeded(onShownOrChanged), onRideRequested(askToRide)];
    void refresh().then(() => setTimeout(() => (opening = false), OPENING_MS));
    return () => unlisteners.forEach((pending) => void pending.then((unlisten) => unlisten()));
  });
</script>

<svelte:window onkeydown={onEscape} />

<main>
  <!-- The header doubles as the window's title bar: drag it to move the window. -->
  <header data-tauri-drag-region>
    <span class="brand" data-tauri-drag-region>
      <span class="hat" aria-hidden="true"><AvatarIcon icon="hat" size={17} /></span>
      <span class="display title">Yee-haw</span>
    </span>
    {#if board?.kind === "ready"}
      <button
        class="add"
        aria-label="New rider"
        title="New rider"
        disabled={busy !== null}
        onclick={() => (addingRider = true)}>+</button
      >
    {/if}
  </header>

  {#if failure}
    <div class="failure" role="alert">
      <span class="display">Trouble in town</span>
      <p class="typewriter">{failure}</p>
      <button aria-label="Dismiss" onclick={() => (failure = null)}>×</button>
    </div>
  {/if}

  <div class="board-area">
    <div class="corner"><SunsetCowboy /></div>
    <section class="board">
      {#if board === null}
        <p class="loading typewriter">Riding in…</p>
      {:else if board.kind === "fresh"}
        <FreshSetup
          claudeCodeEmail={board.claudeCodeEmail}
          disabled={busy !== null}
          onsubmit={(name) =>
            perform({ label: "Setting up camp…", request: () => api.initAccount(name) })}
        />
      {:else if board.kind === "legacyFound"}
        <ImportSetup
          setup={board}
          disabled={busy !== null}
          onsubmit={(answers) =>
            perform({
              label: "Rounding up your riders…",
              request: (sessions) => api.importSetup({ ...answers, sessions }),
            })}
        />
      {:else}
        <PosterBoard
          accounts={board.accounts}
          disabled={busy !== null}
          {stampedCommand}
          entering={opening}
          onswitch={(account) => (confirmingSwitch = account)}
          onedit={startEditing}
          onremove={(account) =>
            perform({
              label: "Running 'em out of town…",
              request: () => api.removeAccount(account.command),
            })}
        />
      {/if}
    </section>
  </div>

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
  {#if confirmingSwitch}
    {@const account = confirmingSwitch}
    <ConfirmSwitch
      {account}
      onconfirm={() => switchTo(account)}
      oncancel={() => (confirmingSwitch = null)}
    />
  {/if}
  {#if addingRider}
    <NewRiderDialog
      disabled={busy !== null}
      onadd={addRider}
      oncancel={() => (addingRider = false)}
    />
  {/if}
  {#if showingAbout}
    <About onclose={() => (showingAbout = false)} />
  {/if}
</main>

<style>
  main {
    position: relative;
    box-sizing: border-box;
    height: 100%;
    display: flex;
    flex-direction: column;
    overflow: hidden;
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

  /* The standard 28-point macOS title bar; the window buttons sit centered over its left end. */
  header {
    height: 28px;
    box-sizing: border-box;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 0 8px 0 76px;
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
    font-size: 15px;
    color: var(--orange);
    letter-spacing: 0.05em;
    text-shadow:
      0 1px 0 #1a100a,
      0 -1px 0 rgba(255, 255, 255, 0.08);
  }

  .add {
    width: 22px;
    height: 20px;
    display: grid;
    place-items: center;
    border-radius: 4px;
    font-family: var(--font-display);
    font-size: 17px;
    line-height: 1;
    color: var(--orange);
    box-shadow: inset 0 0 0 1px rgba(227, 207, 168, 0.25);
  }

  .add:hover:not(:disabled) {
    color: var(--parchment);
    background: var(--orange-deep);
    box-shadow: none;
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

  /* The sunset is painted on the board's corner; the posters scroll over it. */
  .board-area {
    position: relative;
    flex: 1;
    min-height: 0;
  }

  .corner {
    position: absolute;
    right: 0;
    bottom: 0;
  }

  .board {
    position: absolute;
    inset: 0;
    overflow-y: auto;
    padding: 22px 24px 26px;
  }

  .loading {
    margin: 40px 0;
    text-align: center;
    color: var(--sand);
  }
</style>
