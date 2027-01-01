<script lang="ts">
  import { getVersion } from "@tauri-apps/api/app";
  import { onMount } from "svelte";
  import { api, asCommandError, type Link } from "./api";
  import appIcon from "../../src-tauri/icons/app-icon.svg";
  import BackButton from "./BackButton.svelte";
  import LinkIcon from "./LinkIcon.svelte";
  import { tornEdge } from "./looks";

  // The About page, printed as the front page of a frontier newspaper: the app, its maker and a
  // coffee ad. Every link opens in the browser.
  interface Props {
    onclose: () => void;
    /** Reports a link the browser could not open. */
    onfailure: (message: string) => void;
  }

  let { onclose, onfailure }: Props = $props();

  let version = $state<string | null>(null);

  onMount(() => {
    // The version is a detail; without it the page still says everything it must.
    getVersion()
      .then((value) => (version = value))
      .catch(() => (version = null));
  });

  function open(link: Link): void {
    api.openLink(link).catch((error: unknown) => {
      const problem = asCommandError(error);
      onfailure(problem.kind === "failed" ? problem.message : "The link could not be opened.");
    });
  }
</script>

<div class="page">
  <BackButton onclick={onclose} />

  <article class="sheet" aria-labelledby="gazette-title">
    <div class="paper torn-paper" style:clip-path={tornEdge("about-gazette")}>
      <div class="dateline typewriter">
        <span>{version ? `Vol. ${version}` : "Latest edition"}</span>
        <span>Free · MIT License</span>
        <span>Price: one click</span>
      </div>
      <h1 id="gazette-title" class="display masthead">The Yee-haw Gazette</h1>
      <div class="rule" aria-hidden="true"></div>

      <div class="columns">
        <section class="story">
          <h2 class="display headline">Riders Switch AI Accounts in One Click</h2>
          <p class="kicker typewriter">— A new tool rides into town —</p>
          <div class="text">
            <p>
              Yee-haw keeps all your AI accounts on one computer and switches between them in one
              click. Every account keeps its own login and chats, and everything stays on
              your computer.
            </p>
            <p>
              It rides with Claude Desktop and Claude Code, and with ChatGPT and Codex: pick a
              poster, and the app and its command line tool switch to that account together.
            </p>
          </div>
          <div class="source">
            <button class="stamp-button quiet" onclick={() => open("repository")}>
              <LinkIcon icon="github" /> Read the source on GitHub <span aria-hidden="true">↗</span>
            </button>
            <span class="typewriter address">github.com/AtaOzeren/Yee-haw</span>
          </div>
        </section>

        <aside class="author" aria-labelledby="author-title">
          <h3 id="author-title" class="display">About the Author</h3>
          <div class="byline">
            <img class="app-icon" src={appIcon} alt="" />
            <span>
              <span class="display name">Ata Özeren</span>
              <span class="typewriter role">Builder of Yee-haw</span>
            </span>
          </div>
          <button class="link typewriter" onclick={() => open("website")}>
            <LinkIcon icon="globe" /> ataozeren.com <span aria-hidden="true">↗</span>
          </button>
          <button class="link typewriter" onclick={() => open("profile")}>
            <LinkIcon icon="github" /> github.com/AtaOzeren <span aria-hidden="true">↗</span>
          </button>

          <div class="ad">
            <span class="display ad-title">Wanted: Coffee</span>
            <span class="cup"><LinkIcon icon="cup" size={30} /></span>
            <p>The author runs on coffee. Generous riders may leave one at the saloon.</p>
            <button class="stamp-button" onclick={() => open("coffee")}>
              <LinkIcon icon="cup" size={15} /> Buy me a coffee <span aria-hidden="true">↗</span>
            </button>
          </div>
        </aside>
      </div>

      <div class="rule" aria-hidden="true"></div>
      <p class="slogan typewriter">This town's big enough for all your accounts.</p>
    </div>
  </article>
</div>

<style>
  /* The sheet sits in the middle when it fits and scrolls when the window is small. */
  .page {
    position: absolute;
    inset: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    align-items: center;
    padding: 36px 24px calc(var(--card-lift) - 6px);
    scrollbar-color: var(--saddle) transparent;
    scrollbar-width: thin;
    mask-image: var(--scroll-fade);
  }

  /* The shadow is a filter, so it follows the torn edge. */
  .sheet {
    width: min(840px, 100%);
    margin: auto 0;
    filter: drop-shadow(0 4px 6px rgba(0, 0, 0, 0.55));
  }

  .paper {
    padding: 18px 28px 14px;
  }

  .dateline {
    display: flex;
    justify-content: space-between;
    gap: 12px;
    font-size: 10.5px;
    letter-spacing: 0.12em;
    text-transform: uppercase;
    color: var(--ink-faded);
  }

  .masthead {
    margin: 2px 0 0;
    text-align: center;
    font-size: 44px;
    line-height: 1.05;
  }

  .rule {
    height: 5px;
    margin: 6px 0;
    border-top: 1px solid var(--ink);
    border-bottom: 3px double var(--ink);
  }

  .columns {
    display: grid;
    grid-template-columns: 1fr 250px;
    margin-top: 6px;
  }

  .story {
    padding-right: 18px;
    border-right: 1px solid rgba(43, 27, 18, 0.4);
  }

  .headline {
    margin: 0;
    font-size: 24px;
    line-height: 1.1;
    color: var(--brick);
  }

  .kicker {
    margin: 4px 0 8px;
    font-size: 11px;
    color: var(--ink-faded);
  }

  /* One paragraph per column. A grid, as WebKit carries a paragraph's margin over into the next
     column of a multi-column text, which then starts lower. */
  .text {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px 18px;
    margin-bottom: 8px;
    font-size: 12.5px;
    line-height: 1.5;
    text-align: justify;
    user-select: text;
    -webkit-user-select: text;
  }

  .text p {
    margin: 0;
  }

  /* A woodtype drop cap opens the story. */
  .text p:first-child::first-letter {
    float: left;
    margin: 3px 6px 0 0;
    font-family: var(--font-display);
    font-size: 38px;
    line-height: 0.85;
    color: var(--brick);
  }

  .source {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 10px;
    margin-top: 6px;
  }

  .source .stamp-button {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }

  .address {
    font-size: 10.5px;
    color: var(--ink-faded);
  }

  .author {
    padding-left: 18px;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 7px;
  }

  .author h3 {
    align-self: stretch;
    margin: 0;
    padding-bottom: 3px;
    font-size: 15px;
    font-weight: 400;
    letter-spacing: 0.08em;
    border-bottom: 1px solid var(--ink);
  }

  .byline {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  /* Yee-haw's own app icon. Its canvas keeps the macOS margin around the 824-pixel body
     (100 of 1024 pixels on each side); the negative margin lines the body up with the text. */
  .app-icon {
    width: 64px;
    height: 64px;
    flex: none;
    margin: -6px;
    filter: drop-shadow(0 2px 3px rgba(0, 0, 0, 0.35));
  }

  .name {
    display: block;
    font-size: 17px;
    line-height: 1;
  }

  .role {
    font-size: 10.5px;
    color: var(--ink-faded);
  }

  .link {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 11.5px;
    color: var(--ink);
  }

  .link:hover {
    color: var(--orange-deep);
  }

  .ad {
    align-self: stretch;
    margin-top: 4px;
    padding: 8px 10px 10px;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 3px;
    text-align: center;
    border: 2px solid var(--ink);
    background: rgba(246, 180, 106, 0.18);
  }

  .ad-title {
    font-size: 16px;
    letter-spacing: 0.1em;
    text-transform: uppercase;
    color: var(--brick);
  }

  .cup {
    display: flex;
    color: var(--saddle);
  }

  .ad p {
    margin: 0 0 4px;
    font-size: 11.5px;
    line-height: 1.4;
  }

  .ad .stamp-button {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }

  .slogan {
    margin: 0;
    text-align: center;
    font-size: 11.5px;
    letter-spacing: 0.06em;
    color: var(--saddle);
  }

  .dateline span {
    white-space: nowrap;
  }

  /* A narrow window prints the paper in one column. */
  @media (max-width: 720px) {
    .dateline {
      flex-wrap: wrap;
      justify-content: center;
    }

    .masthead {
      font-size: 32px;
    }

    .columns {
      grid-template-columns: 1fr;
    }

    .story {
      padding: 0 0 12px;
      border-right: none;
      border-bottom: 1px solid rgba(43, 27, 18, 0.4);
    }

    .text {
      grid-template-columns: 1fr;
    }

    .author {
      padding: 12px 0 0;
    }
  }
</style>
