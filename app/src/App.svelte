<script lang="ts">
  import { onMount } from "svelte";
  import {
    api,
    asCommandError,
    onRefreshNeeded,
    type Account,
    type PanelState,
    type Sessions,
  } from "./lib/api";
  import AccountList from "./lib/AccountList.svelte";
  import FreshSetup from "./lib/FreshSetup.svelte";
  import Footer from "./lib/Footer.svelte";
  import ImportSetup from "./lib/ImportSetup.svelte";
  import SessionsQuestion from "./lib/SessionsQuestion.svelte";

  /** A request the backend may refuse while Claude Code sessions run; it is then retried. */
  interface Action {
    label: string;
    request: (sessions: Sessions) => Promise<void>;
  }

  let panel = $state<PanelState | null>(null);
  let busy = $state<string | null>(null);
  let failure = $state<string | null>(null);
  let refused = $state<(Action & { count: number }) | null>(null);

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
        if (result.relaunchError) {
          failure = `Ridin' as ${result.account}, but Claude Desktop did not start (${result.relaunchError}). Open it yourself.`;
        } else {
          await api.hidePanel();
        }
      },
    });
  }

  function hideOnEscape(event: KeyboardEvent): void {
    if (event.key === "Escape") void api.hidePanel();
  }

  onMount(() => {
    let stopListening: (() => void) | undefined;
    void onRefreshNeeded(refresh).then((unlisten) => (stopListening = unlisten));
    void refresh();
    return () => stopListening?.();
  });
</script>

<svelte:window onkeydown={hideOnEscape} />

<main class="panel">
  <header>
    <span class="brand">Yee-haw</span>
    {#if activeName}
      <span class="muted">Ridin' as <strong>{activeName}</strong></span>
    {/if}
  </header>

  {#if failure}
    <div class="failure" role="alert">
      <span>{failure}</span>
      <button aria-label="Dismiss" onclick={() => (failure = null)}>×</button>
    </div>
  {/if}

  <section class="content">
    {#if refused}
      {@const retry = refused}
      <SessionsQuestion
        count={retry.count}
        onconfirm={() => perform(retry, "allow")}
        oncancel={() => (refused = null)}
      />
    {:else if panel === null}
      <p class="muted">Loading…</p>
    {:else if panel.kind === "fresh"}
      <FreshSetup
        claudeCodeEmail={panel.claudeCodeEmail}
        disabled={busy !== null}
        onsubmit={(name) => perform({ label: "Setting up…", request: () => api.initAccount(name) })}
      />
    {:else if panel.kind === "legacyFound"}
      <ImportSetup
        setup={panel}
        disabled={busy !== null}
        onsubmit={(answers) =>
          perform({
            label: "Bringing your accounts in…",
            request: (sessions) => api.importSetup({ ...answers, sessions }),
          })}
      />
    {:else}
      <AccountList
        accounts={panel.accounts}
        disabled={busy !== null}
        onswitch={switchTo}
        onadd={(name) => perform({ label: "Adding…", request: () => api.addAccount(name) })}
        onrename={(account, name) =>
          perform({ label: "Renaming…", request: () => api.renameAccount(account.command, name) })}
        onremove={(account) =>
          perform({ label: "Removing…", request: () => api.removeAccount(account.command) })}
      />
    {/if}
  </section>

  {#if busy}
    <div class="busy" role="status">
      <span class="spinner" aria-hidden="true"></span>
      {busy}
    </div>
  {/if}

  <Footer />
</main>

<style>
  .panel {
    box-sizing: border-box;
    height: 100%;
    display: flex;
    flex-direction: column;
    background: var(--leather);
    border: 1px solid var(--saddle);
    border-radius: var(--panel-radius);
    overflow: hidden;
  }

  header {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 8px;
    padding: 14px 16px 10px;
    border-bottom: 1px solid var(--saddle);
  }

  .brand {
    font-size: 16px;
    font-weight: 700;
    color: var(--orange);
    letter-spacing: 0.02em;
  }

  .failure {
    display: flex;
    gap: 8px;
    align-items: flex-start;
    margin: 10px 12px 0;
    padding: 8px 10px;
    border-radius: var(--radius);
    background: color-mix(in srgb, var(--danger) 20%, var(--leather));
    border: 1px solid var(--danger);
    user-select: text;
    -webkit-user-select: text;
  }

  .failure span {
    flex: 1;
  }

  .content {
    flex: 1;
    overflow-y: auto;
    padding: 12px;
  }

  .busy {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 10px 16px;
    border-top: 1px solid var(--saddle);
    color: var(--sand);
  }

  .spinner {
    width: 12px;
    height: 12px;
    border: 2px solid var(--saddle);
    border-top-color: var(--orange);
    border-radius: 50%;
    animation: spin 0.8s linear infinite;
  }

  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
</style>
