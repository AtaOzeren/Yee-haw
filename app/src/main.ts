import { isTauri } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { mount } from "svelte";
import App from "./App.svelte";
import "./app.css";
import type { BoardMode } from "./lib/api";

/** The Rust side opens the same page in the app window ("main") and in the menu bar panel. */
const APP_WINDOW = "main";

async function start(): Promise<void> {
  // Opened in a plain browser during development: answer the Rust commands with sample data.
  if (import.meta.env.DEV && !isTauri()) {
    const { installPreviewMocks } = await import("./lib/preview-mocks");
    installPreviewMocks(new URLSearchParams(location.search));
  }
  const target = document.getElementById("app");
  if (!target) {
    throw new Error("The page has no #app element to show the board in.");
  }
  const mode: BoardMode = getCurrentWindow().label === APP_WINDOW ? "window" : "panel";
  mount(App, { target, props: { mode } });
}

void start();
