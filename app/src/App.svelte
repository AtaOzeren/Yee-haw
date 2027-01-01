<script lang="ts">
  import { onMount } from "svelte";
  import AboutPage from "./lib/AboutPage.svelte";
  import {
    api,
    asCommandError,
    onRefreshNeeded,
    onRideTrouble,
    type Account,
    type AccountKey,
    type Board,
    type Chat,
    type ColorName,
    type IconName,
    type RideTrouble,
    type Sessions,
  } from "./lib/api";
  import ConfirmQuit from "./lib/ConfirmQuit.svelte";
  import ConfirmSwitch from "./lib/ConfirmSwitch.svelte";
  import EditAccount from "./lib/EditAccount.svelte";
  import { ridersOf } from "./lib/express";
  import Footer from "./lib/Footer.svelte";
  import { boardIn, boardOut, liftOut, tossIn } from "./lib/motion";
  import FreshSetup from "./lib/FreshSetup.svelte";
  import ImportSetup from "./lib/ImportSetup.svelte";
  import NewRiderDialog from "./lib/NewRiderDialog.svelte";
  import type { Page } from "./lib/pages";
  import { drawsTitleBar, sendsChats } from "./lib/platform";
  import PonyExpress from "./lib/PonyExpress.svelte";
  import PosterBoard from "./lib/PosterBoard.svelte";
  import { lastTab, rememberTab, tabsOf, wordsOf, type ServiceName } from "./lib/services";
  import ServiceNotice from "./lib/ServiceNotice.svelte";
  import ServiceTabs from "./lib/ServiceTabs.svelte";
  import SessionsQuestion from "./lib/SessionsQuestion.svelte";
  import SunsetCowboy from "./lib/SunsetCowboy.svelte";
  import Tumbleweed from "./lib/Tumbleweed.svelte";

  /** Long enough for every poster of the opening line-up to be hung up and nailed. */
  const OPENING_MS = 2400;

  /** A request the backend may refuse while sessions of the service run; it is then retried. */
  interface Action {
    service: ServiceName;
    label: string;
    request: (sessions: Sessions) => Promise<void>;
  }

  let board = $state<Board | null>(null);
  /** The tab opened last; its service may have no tab any more, or not yet. */
  let chosenTab = $state<ServiceName>(lastTab(localStorage));
  let busy = $state<string | null>(null);
  let failure = $state<string | null>(null);
  let refused = $state<(Action & { count: number }) | null>(null);
  /** The account being edited, and the name and look chosen so far. */
  let editing = $state<{
    service: ServiceName;
    account: Account;
    name: string;
    icon: IconName;
    color: ColorName;
  } | null>(null);
  let page = $state<Page>("board");
  /** The account whose chats the Pony Express shows; null for one in use. */
  let sender = $state<AccountKey | null>(null);
  /** The service a new account is being named for. */
  let addingRider = $state<ServiceName | null>(null);
  /** The account picked on the board, waiting for "Ride". */
  let confirmingSwitch = $state<{ service: ServiceName; account: Account } | null>(null);
  let confirmingQuit = $state(false);
  /** The account just switched to. */
  let stamped = $state<AccountKey | null>(null);
  /** The posters are hung up one after another once, when the app starts. */
  let opening = $state(true);

  const tabs = $derived(tabsOf(board));
  /** The open tab: everything on the board is about this service. */
  const service = $derived(tabs.includes(chosenTab) ? chosenTab : (tabs[0] ?? chosenTab));
  const tab = $derived(board?.[service]);
  /** New riders join once the first account is set up; before that, the board asks for it. */
  const takesRiders = $derived(tabs.some((each) => board?.[each].kind === "ready"));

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
      if (problem.kind === "sessionsRunning") {
        refused = { ...action, count: problem.count };
      } else {
        failure = problem.message;
      }
    } finally {
      busy = null;
      await refresh();
    }
  }

  function openTab(chosen: ServiceName): void {
    chosenTab = chosen;
    page = "board";
    rememberTab(localStorage, chosen);
  }

  /** The new rider dialog opens over the board, so other pages make way for it. */
  function addRiderFromAnywhere(): void {
    page = "board";
    addingRider = service;
  }

  function addRider(owner: ServiceName, name: string): void {
    addingRider = null;
    const isFirst = board?.[owner].kind === "fresh";
    void perform({
      service: owner,
      label: "Posting a new bounty…",
      request: async () => {
        await (isFirst ? api.initAccount(owner, name) : api.addAccount(owner, name));
        openTab(owner);
      },
    });
  }

  function switchTo(owner: ServiceName, account: Account): void {
    confirmingSwitch = null;
    void perform(switching(owner, account));
  }

  function switching(owner: ServiceName, account: Account): Action {
    const key = { service: owner, command: account.command };
    return {
      service: owner,
      label: `Saddling up as ${account.name}…`,
      request: async (sessions) => {
        const result = await api.switchAccount(key, sessions);
        stamped = key;
        if (result.relaunchError) {
          failure = notRelaunched(owner, result.account, result.relaunchError);
        }
      },
    };
  }

  function openExpress(): void {
    const active = ridersOf(board).filter(({ account }) => account.active);
    const rider = active.find((each) => each.service === service) ?? active[0];
    sender = rider ? { service: rider.service, command: rider.account.command } : null;
    page = "express";
  }

  function sendChat(from: ServiceName, chat: Chat, to: AccountKey, account: Account): void {
    void perform({
      service: to.service,
      label: `Riding to ${account.name} with the mail…`,
      request: async (sessions) => {
        const result = await api.sendChat(chat.id, from, to, sessions);
        openTab(to.service);
        if (!account.active) stamped = to;
        if (result.relaunchError) {
          const problem = notRelaunched(to.service, result.account, result.relaunchError);
          failure = `${problem} Then send the chat again.`;
        }
      },
    });
  }

  function notRelaunched(owner: ServiceName, account: string, error: string): string {
    const app = wordsOf(owner).desktopApp;
    return `Ridin' as ${account}, but ${app} did not start (${error}). Open it yourself.`;
  }

  /** A switch picked in the menu bar menu needs an answer or went wrong: show it here. */
  async function showRideTrouble(trouble: RideTrouble): Promise<void> {
    switch (trouble.kind) {
      case "failed":
        failure = trouble.message;
        return;
      case "relaunchFailed":
        openTab(trouble.service);
        failure = notRelaunched(trouble.service, trouble.account, trouble.error);
        return;
      case "sessionsRunning": {
        openTab(trouble.service);
        await refresh();
        const state = board?.[trouble.service];
        if (state?.kind !== "ready") return;
        const account = state.accounts.find((candidate) => candidate.command === trouble.command);
        if (account) refused = { ...switching(trouble.service, account), count: trouble.count };
      }
    }
  }

  function startEditing(account: Account): void {
    const { name, icon, color } = account;
    editing = { service, account, name, icon, color };
  }

  function saveEdit(): void {
    if (!editing) return;
    const { service: owner, account, icon, color } = editing;
    const name = editing.name.trim();
    editing = null;
    const unchanged = name === account.name && icon === account.icon && color === account.color;
    if (unchanged) return;
    void perform({
      service: owner,
      label: "Repainting the poster…",
      request: () =>
        api.editAccount({ service: owner, command: account.command, name, icon, color }),
    });
  }

  /** Escape closes whatever dialog is on top. */
  function onEscape(event: KeyboardEvent): void {
    if (event.key !== "Escape") return;
    if (editing) editing = null;
    else if (confirmingSwitch) confirmingSwitch = null;
    else if (confirmingQuit) confirmingQuit = false;
    else if (addingRider) addingRider = null;
    else if (refused) refused = null;
    else page = "board";
  }

  function onShownOrChanged(): void {
    stamped = null;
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
    {#if page === "about"}
      <div class="view" in:tossIn out:liftOut>
        <AboutPage
          onclose={() => (page = "board")}
          onfailure={(message) => (failure = message)}
        />
      </div>
    {:else if page === "express" && board}
      <div class="view" in:tossIn out:liftOut>
        <PonyExpress
          {board}
          bind:sender
          disabled={busy !== null}
          onsend={sendChat}
          onclose={() => (page = "board")}
        />
      </div>
    {:else}
      <div class="view board-page" in:boardIn out:boardOut>
        <div class="corner"><SunsetCowboy /></div>
        <ServiceTabs {board} {tabs} selected={service} onselect={openTab} />
        <div class="board" id="board" role="tabpanel" aria-labelledby="tab-{service}">
          <!-- What is open or typed on one tab is not meant for the other. -->
          {#key service}
            {#if tab === undefined}
              <p class="loading typewriter">Riding in…</p>
            {:else if tab.kind === "absent" || tab.kind === "unreadable"}
              <ServiceNotice {service} trouble={tab.kind === "unreadable" ? tab.message : null} />
            {:else if tab.kind === "fresh"}
              <FreshSetup
                {service}
                signedInAs={tab.signedInAs}
                disabled={busy !== null}
                onsubmit={(name) =>
                  perform({
                    service,
                    label: "Setting up camp…",
                    request: () => api.initAccount(service, name),
                  })}
              />
            {:else if tab.kind === "legacyFound"}
              <ImportSetup
                setup={tab}
                disabled={busy !== null}
                onsubmit={(answers) =>
                  perform({
                    service,
                    label: "Rounding up your riders…",
                    request: (sessions) => api.importSetup({ ...answers, sessions }),
                  })}
              />
            {:else}
              <PosterBoard
                {service}
                accounts={tab.accounts}
                disabled={busy !== null}
                stampedCommand={stamped?.service === service ? stamped.command : null}
                entering={opening}
                onswitch={(account) => (confirmingSwitch = { service, account })}
                onedit={startEditing}
                onremove={(account) =>
                  perform({
                    service,
                    label: "Running 'em out of town…",
                    request: () => api.removeAccount({ service, command: account.command }),
                  })}
              />
            {/if}
          {/key}
        </div>
      </div>
    {/if}
  </div>

  {#if busy}
    <Tumbleweed label={busy} />
  {/if}

  <Footer
    onnewrider={takesRiders ? addRiderFromAnywhere : null}
    disabled={busy !== null}
    {page}
    onexpress={sendsChats && ridersOf(board).length > 0 ? openExpress : null}
    onabout={() => (page = "about")}
    onquit={() => (confirmingQuit = true)}
  />

  {#if refused}
    {@const retry = refused}
    <SessionsQuestion
      service={retry.service}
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
    {@const picked = confirmingSwitch}
    <ConfirmSwitch
      service={picked.service}
      account={picked.account}
      onconfirm={() => switchTo(picked.service, picked.account)}
      oncancel={() => (confirmingSwitch = null)}
    />
  {/if}
  {#if addingRider && board}
    {@const owner = addingRider}
    <NewRiderDialog
      {board}
      bind:service={addingRider}
      disabled={busy !== null}
      onadd={(name) => addRider(owner, name)}
      oncancel={() => (addingRider = null)}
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

  .board-page {
    display: flex;
    flex-direction: column;
  }

  .corner {
    position: absolute;
    right: 0;
    bottom: 0;
  }

  .board {
    /* Above the sunset, which is out of the flow. */
    position: relative;
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 22px 24px 26px;
  }

  .loading {
    margin: 40px 0;
    text-align: center;
    color: var(--sand);
  }
</style>
