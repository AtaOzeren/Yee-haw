<script lang="ts">
  import { onMount } from "svelte";
  import AboutPage from "./lib/AboutPage.svelte";
  import {
    api,
    asCommandError,
    onRefreshNeeded,
    onRideTrouble,
    type Account,
    type BoardState,
    type ColorName,
    type IconName,
    type RideTrouble,
    type Sessions,
  } from "./lib/api";
  import ConfirmQuit from "./lib/ConfirmQuit.svelte";
  import ConfirmSwitch from "./lib/ConfirmSwitch.svelte";
  import EditAccount from "./lib/EditAccount.svelte";
  import Footer from "./lib/Footer.svelte";
  import { boardIn, boardOut, liftOut, tossIn } from "./lib/motion";
  import FreshSetup from "./lib/FreshSetup.svelte";
  import ImportSetup from "./lib/ImportSetup.svelte";
  import NewRiderDialog from "./lib/NewRiderDialog.svelte";
  import { drawsTitleBar } from "./lib/platform";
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
  /** The account picked on the board, waiting for "Ride". */
  let confirmingSwitch = $state<Account | null>(null);
  let confirmingQuit = $state(false);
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

  /** The new rider dialog opens over the board, so the About page makes way for it. */
  function addRiderFromAnywhere(): void {
    showingAbout = false;
    addingRider = true;
  }

  function addRider(name: string): void {
    addingRider = false;
    void perform({ label: "Posting a new bounty…", request: () => api.addAccount(name) });
  }

  function switchTo(account: Account): void {
    confirmingSwitch = null;
    void perform(switching(account));
  }

  function switching(account: Account): Action {
    return {
      label: `Saddling up as ${account.name}…`,
      request: async (sessions) => {
        const result = await api.switchAccount(account.command, sessions);
        stampedCommand = account.command;
        if (result.relaunchError) {
          failure = notRelaunched(result.account, result.relaunchError);
        }
      },
    };
  }

  function notRelaunched(account: string, error: string): string {
    return `Ridin' as ${account}, but Claude Desktop did not start (${error}). Open it yourself.`;
  }

  /** A switch picked in the menu bar menu needs an answer or went wrong: show it here. */
  async function showRideTrouble(trouble: RideTrouble): Promise<void> {
    switch (trouble.kind) {
      case "failed":
        failure = trouble.message;
        return;
      case "relaunchFailed":
        failure = notRelaunched(trouble.account, trouble.error);
        return;
      case "claudeCodeRunning": {
        await refresh();
        if (board?.kind !== "ready") return;
        const account = board.accounts.find((candidate) => candidate.command === trouble.command);
        if (account) refused = { ...switching(account), count: trouble.count };
      }
    }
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
    else if (confirmingQuit) confirmingQuit = false;
    else if (addingRider) addingRider = false;
    else if (showingAbout) showingAbout = false;
    else if (refused) refused = null;
  }

  function onShownOrChanged(): void {
    stampedCommand = null;
    void refresh();
  }

  onMount(() => {
    const unlisteners = [onRefreshNeeded(onShownOrChanged), onRideTrouble(showRideTrouble)];
    void refresh().then(() => setTimeout(() => (opening = false), OPENING_MS));
    return () => unlisteners.forEach((pending) => void pending.then((unlisten) => unlisten()));
  });
</script>

<svelte:window onkeydown={onEscape} />

<main>
  {#if drawsTitleBar}
    <!-- The window's title bar, empty but for the window buttons: drag it to move the window. -->
    <div class="title-bar" data-tauri-drag-region></div>
  {/if}

  {#if failure}
    <div class="failure" role="alert">
      <span class="display">Trouble in town</span>
      <p class="typewriter">{failure}</p>
      <button aria-label="Dismiss" onclick={() => (failure = null)}>×</button>
    </div>
  {/if}

  <div class="board-area">
    {#if showingAbout}
      <div class="view" in:tossIn out:liftOut>
        <AboutPage
          onclose={() => (showingAbout = false)}
          onfailure={(message) => (failure = message)}
        />
      </div>
    {:else}
      <div class="view" in:boardIn out:boardOut>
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
    {/if}
  </div>

  {#if busy}
    <Tumbleweed label={busy} />
  {/if}

  <Footer
    onnewrider={board?.kind === "ready" ? addRiderFromAnywhere : null}
    disabled={busy !== null}
    aboutShown={showingAbout}
    onabout={() => (showingAbout = true)}
    onquit={() => (confirmingQuit = true)}
  />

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
  {#if confirmingQuit}
    <ConfirmQuit onconfirm={() => api.quit()} oncancel={() => (confirmingQuit = false)} />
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
</main>

<style>
  main {
    position: relative;
    box-sizing: border-box;
    height: 100%;
    display: flex;
    flex-direction: column;
    overflow: hidden;
    /* Canyon at dusk: dark at the top, warming toward the sunset in the corner. */
    background: linear-gradient(
      to bottom,
      var(--canyon-shadow),
      var(--canyon-wall) 48%,
      var(--canyon-red)
    );
  }

  /* The standard 28-point macOS title bar, with the window buttons over its left end. */
  .title-bar {
    flex: none;
    height: 28px;
    background:
      var(--grain),
      linear-gradient(to bottom, var(--leather-light), var(--leather));
    box-shadow: 0 2px 6px rgba(0, 0, 0, 0.45);
    z-index: 1;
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

  /* The sunset is painted on the board's corner; the posters scroll over it. Pages moving in
     and out stay inside, below the title bar. */
  .board-area {
    position: relative;
    flex: 1;
    min-height: 0;
    overflow: hidden;
  }

  /* The board and the About page, one over the other while they swap. */
  .view {
    position: absolute;
    inset: 0;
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
