import { isTauri } from "@tauri-apps/api/core";
import { mount } from "svelte";
import App from "./App.svelte";
import "./app.css";

async function start(): Promise<void> {
  // Opened in a plain browser during development: answer the Rust commands with sample data.
  if (import.meta.env.DEV && !isTauri()) {
    const { installPreviewMocks } = await import("./lib/preview-mocks");
    installPreviewMocks(new URLSearchParams(location.search).get("state"));
  }
  const target = document.getElementById("app");
  if (!target) {
    throw new Error("The page has no #app element to show the board in.");
  }
  document.documentElement.classList.toggle("windows", __SYSTEM__ === "windows");
  // The board's own opening line-up greets the user; view transitions start with the first change.
  mount(App, { target, intro: false });
}

void start();
