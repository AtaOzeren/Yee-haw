import assert from "node:assert/strict";
import { describe, test } from "node:test";
import type { Account, Board, Chat } from "./api.ts";
import {
  ageOf,
  arrivalOf,
  canReceive,
  chatsOf,
  foldersOf,
  idOf,
  matching,
  noteOn,
  questionOn,
  ridersOf,
} from "./express.ts";
import type { ServiceName } from "./services.ts";

const chat = (title: string, folder: string | null = null, listedBy: string[] = []): Chat => ({
  id: title,
  title,
  folder,
  path: folder && `/work/${folder}`,
  lastActive: 0,
  listedBy,
});

const ACCOUNT: Account = {
  name: "Ata",
  command: "ata",
  icon: "hat",
  color: "orange",
  active: false,
  signedInAs: null,
  hasDesktopData: false,
};

describe("the search", () => {
  const chats = [chat("Sayım stok bugını düzelt", "ayar_oto"), chat("Tray icon", "Yee-haw")];
  const titles = (search: string) => matching(chats, search).map((found) => found.title);

  test("shows everything when it is empty", () => {
    assert.equal(titles("").length, 2);
    assert.equal(titles("  ").length, 2);
  });

  test("looks at titles and folders, whatever the case", () => {
    assert.deepEqual(titles("TRAY"), ["Tray icon"]);
    assert.deepEqual(titles("yee icon"), ["Tray icon"]);
    assert.deepEqual(titles("tray ayar"), []);
  });

  test("does not insist on Turkish letters, and understands them", () => {
    for (const search of ["sayim bugini", "SAYIM", "duzelt", "düzelt", "SAYİM"]) {
      assert.deepEqual(titles(search), ["Sayım stok bugını düzelt"], search);
    }
  });
});

test("an account has its own chats and those of the terminal", () => {
  const chats = [
    chat("mine", null, ["ata"]),
    chat("ours", null, ["ahmet", "ata"]),
    chat("theirs", null, ["ahmet"]),
    chat("terminal"),
  ];
  assert.deepEqual(
    chatsOf(ACCOUNT, chats).map((found) => found.title),
    ["mine", "ours", "terminal"],
  );
});

describe("folders", () => {
  const shape = (chats: Chat[]) =>
    foldersOf(chats).map(({ name, chats: inside }) => [name, ...inside.map(({ title }) => title)]);

  test("are in the order of their latest chats", () => {
    const chats = [chat("a", "shop"), chat("b", "app"), chat("c", "shop"), chat("d")];
    assert.deepEqual(shape(chats), [["shop", "a", "c"], ["app", "b"], ["No folder", "d"]]);
  });

  test("with the same name stay apart", () => {
    const other = { ...chat("b", "app"), path: "/elsewhere/app" };
    assert.deepEqual(shape([chat("a", "app"), other]), [["app", "a"], ["app", "b"]]);
  });
});

test("ages change units at their boundaries", () => {
  const now = 1_000_000_000;
  const ages: [number, string][] = [
    [-5_000, "just now"],
    [59_999, "just now"],
    [60_000, "1m ago"],
    [3_599_999, "59m ago"],
    [3_600_000, "1h ago"],
    [86_399_999, "23h ago"],
    [86_400_000, "1d ago"],
  ];
  for (const [passed, expected] of ages) assert.equal(ageOf(now - passed, now), expected);
});

test("every account of the services that are set up rides along", () => {
  const ready = { kind: "ready" as const, accounts: [ACCOUNT, { ...ACCOUNT, command: "work" }] };
  const ids = (board: Board | null) => ridersOf(board).map(idOf);
  assert.deepEqual(ids({ claude: ready, chatgpt: { kind: "absent" } }), ["claude/ata", "claude/work"]);
  assert.equal(new Set(ids({ claude: ready, chatgpt: ready })).size, 4);
  assert.deepEqual(ids(null), []);
});

test("an account receives chats once it has logged in", () => {
  assert.equal(canReceive(ACCOUNT), false);
  assert.equal(canReceive({ ...ACCOUNT, active: true }), true);
  assert.equal(canReceive({ ...ACCOUNT, hasDesktopData: true }), true);
  assert.equal(canReceive({ ...ACCOUNT, signedInAs: "a@example.com" }), true);
});

test("the question names the services when the chat changes between them", () => {
  const question = (service: ServiceName) =>
    questionOn({
      from: { service: "claude", account: ACCOUNT },
      chat: chat("Login"),
      to: { service, account: { ...ACCOUNT, command: "b" } },
    });
  assert.equal(question("claude"), "“Login” from Ata to Ata?");
  assert.equal(question("chatgpt"), "“Login” from Ata (Claude) to Ata (ChatGPT)?");
});

describe("the note", () => {
  const note = (from: ServiceName, service: ServiceName, listedBy: string[] = ["ahmet"]) =>
    noteOn({
      from: { service: from, account: { ...ACCOUNT, name: "Ahmet", command: "ahmet" } },
      chat: chat("x", null, listedBy),
      to: { service, account: ACCOUNT },
    });

  test("says that the sender keeps the chat, in every direction", () => {
    assert.match(note("claude", "claude"), /^Ahmet keeps it too: it is one chat/);
    assert.match(note("claude", "chatgpt"), /^Claude keeps the original and ChatGPT gets a copy/);
    assert.match(note("chatgpt", "claude"), /^ChatGPT keeps the original and Claude gets a new copy/);
    assert.match(note("chatgpt", "chatgpt"), /both have it/);
  });

  test("says what stays behind", () => {
    assert.match(note("claude", "claude"), /thinking may stay behind/);
    assert.match(note("claude", "chatgpt"), /images and Claude's thinking stay behind/);
    assert.match(note("chatgpt", "claude"), /Images, Codex's thinking .* stay behind/);
  });

  test("warns about deleting only where the chat is shared", () => {
    const warning = /Deleting it in one account can delete it for both/;
    assert.match(note("claude", "claude"), warning);
    assert.match(note("claude", "claude", ["ahmet", "ata"]), warning);
    for (const [from, to] of [
      ["claude", "chatgpt"],
      ["chatgpt", "claude"],
      ["chatgpt", "chatgpt"],
    ] as const) {
      assert.doesNotMatch(note(from, to), warning);
    }
  });

  test("knows when the account already has the chat", () => {
    assert.match(note("claude", "claude", ["ahmet", "ata"]), /Ata already has/);
  });

  test("does not say an account has a chat of the terminal", () => {
    assert.match(note("claude", "claude", []), /^The terminal keeps it too/);
  });
});

test("only a switch restarts the app", () => {
  assert.equal(arrivalOf("chatgpt", { ...ACCOUNT, active: true }), "ChatGPT opens the chat.");
  assert.equal(arrivalOf("claude", ACCOUNT), "Claude Desktop restarts as Ata.");
});
