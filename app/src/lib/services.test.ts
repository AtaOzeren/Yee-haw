/// <reference types="node" />
// Node's own types serve the tests only; the panel runs in the browser and keeps to vite/client.

import assert from "node:assert/strict";
import { describe, test } from "node:test";
import type { Board, ServiceState } from "./api.ts";
import {
  joiningOf,
  lastTab,
  rememberTab,
  SERVICES,
  tabAfterKey,
  tabsOf,
  wordsOf,
} from "./services.ts";

const READY: ServiceState = { kind: "ready", accounts: [] };
const FRESH: ServiceState = { kind: "fresh", signedInAs: "a@example.com" };
const ABSENT: ServiceState = { kind: "absent" };
const LEGACY: ServiceState = { kind: "legacyFound", active: "a", stored: ["b"], signedInAs: null };
const unreadable = (hasAccounts: boolean): ServiceState => ({
  kind: "unreadable",
  message: "two copies",
  hasAccounts,
});

function storage(): Pick<Storage, "getItem" | "setItem"> {
  const items = new Map<string, string>();
  return {
    getItem: (key) => items.get(key) ?? null,
    setItem: (key, value) => void items.set(key, value),
  };
}

describe("the open tab", () => {
  test("is remembered", () => {
    for (const service of SERVICES) {
      const store = storage();
      rememberTab(store, service);
      assert.equal(lastTab(store), service);
    }
  });

  test("is Claude at first, and when something else was saved", () => {
    assert.equal(lastTab(storage()), "claude");
    assert.equal(lastTab({ getItem: () => "saloon" }), "claude");
  });

  test("does not need a working storage", () => {
    const broken = () => {
      throw new Error("storage is off");
    };
    assert.equal(lastTab({ getItem: broken }), "claude");
    assert.doesNotThrow(() => rememberTab({ setItem: broken }, "chatgpt"));
  });
});

describe("the services with a tab", () => {
  const tabs = (claude: ServiceState, chatgpt: ServiceState) =>
    tabsOf({ claude, chatgpt } satisfies Board);

  test("are the ones with accounts", () => {
    assert.deepEqual(tabs(READY, READY), ["claude", "chatgpt"]);
    for (const other of [FRESH, ABSENT, unreadable(false)]) {
      assert.deepEqual(tabs(READY, other), ["claude"], other.kind);
      assert.deepEqual(tabs(other, READY), ["chatgpt"], other.kind);
    }
  });

  test("include accounts that cannot be shown yet", () => {
    assert.deepEqual(tabs(READY, unreadable(true)), ["claude", "chatgpt"]);
    assert.deepEqual(tabs(LEGACY, READY), ["claude", "chatgpt"]);
    assert.deepEqual(tabs(LEGACY, FRESH), ["claude"]);
  });

  test("are all that can be set up before the first account", () => {
    assert.deepEqual(tabs(FRESH, FRESH), ["claude", "chatgpt"]);
    assert.deepEqual(tabs(ABSENT, FRESH), ["chatgpt"]);
    assert.deepEqual(tabs(FRESH, ABSENT), ["claude"]);
    assert.deepEqual(tabs(unreadable(false), ABSENT), ["claude"]);
    assert.deepEqual(tabs(ABSENT, ABSENT), SERVICES);
  });

  test("are unknown until the board is read", () => {
    assert.deepEqual(tabsOf(null), []);
  });
});

describe("a new rider", () => {
  test("is another account where there are some, and the first one where there are none", () => {
    assert.deepEqual(joiningOf(READY), { kind: "add" });
    assert.deepEqual(joiningOf(FRESH), { kind: "name", signedInAs: "a@example.com" });
  });

  test("cannot join a service that is missing or in trouble", () => {
    for (const state of [ABSENT, LEGACY, unreadable(true)]) {
      assert.equal(joiningOf(state).kind, "closed", state.kind);
    }
  });
});

describe("the keys that move between tabs", () => {
  const after = (key: string, selected: (typeof SERVICES)[number], tabs = SERVICES) =>
    tabAfterKey(key, { tabs, selected });

  test("go around in both directions", () => {
    assert.equal(after("ArrowRight", "claude"), "chatgpt");
    assert.equal(after("ArrowRight", "chatgpt"), "claude");
    assert.equal(after("ArrowLeft", "claude"), "chatgpt");
    assert.equal(after("Home", "chatgpt"), "claude");
    assert.equal(after("End", "claude"), "chatgpt");
  });

  test("stay on the only tab", () => {
    for (const key of ["ArrowRight", "ArrowLeft", "Home", "End"]) {
      assert.equal(after(key, "chatgpt", ["chatgpt"]), "chatgpt");
    }
  });

  test("leave every other key alone", () => {
    assert.equal(after("Enter", "claude"), null);
  });
});

test("the services never share a tab name", () => {
  assert.equal(new Set(SERVICES.map((service) => wordsOf(service).tab)).size, SERVICES.length);
});
