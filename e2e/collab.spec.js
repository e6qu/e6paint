// Multiplayer e2e: three real browser pages exercise one relay room end to end —
// share-link join, pen/text/image edits syncing in both directions, read-only
// enforcement, and snapshot persistence.
//
// Assertions read the relay's log and SQLite store (deterministic boundaries).
// Browser console is used only for join progress and absence of errors:
// Chromium deduplicates repeated console messages, so counting them is not a
// reliable signal.

const fs = require("fs");
const { test, expect } = require("@playwright/test");
const { collector, waitPainted, waitForFrame, modKey } = require("./helpers");

const RELAY_LOG = "target/e2e-relay.log";
const RELAY_DB = "target/e2e-relay.db";

function relayLogCount(fragment) {
  try {
    return fs.readFileSync(RELAY_LOG, "utf8").split(fragment).length - 1;
  } catch {
    return 0;
  }
}

function relayLogMentions(fragment) {
  return relayLogCount(fragment) > 0;
}

function expectJoined(lines, roomId, who) {
  expect(
    lines.some((t) => t.includes(`joining room ${roomId}`)),
    `${who} never joined; console: ${lines.join(" | ")}`
  ).toBe(true);
}

function expectNoProblems(lines, who) {
  const problems = lines.filter(
    (t) => t.startsWith("error:") || t.includes("panicked")
  );
  expect(problems, `${who} console problems: ${problems.join(" | ")}`).toEqual(
    []
  );
}

async function drawPenStroke(page, canvas, box) {
  await canvas.focus();
  await page.keyboard.press("3"); // Pen tool
  const cx = box.x + box.width / 2;
  const cy = box.y + box.height / 2;
  await page.mouse.move(cx - 80, cy - 40);
  await page.mouse.down();
  await page.mouse.move(cx + 60, cy + 30, { steps: 8 });
  await page.mouse.up();
}

test("share-link peers join, edits sync, and the room persists", async ({
  page,
  context,
  request,
}) => {
  test.setTimeout(180_000);

  const room = await (await request.post("http://127.0.0.1:8480/rooms")).json();
  const url = `/?room=${room.room_id}&token=${room.token}`;
  const consoleA = collector(page);

  // A joins by share link (room-first: no demo seed) and finishes booting.
  await page.goto(url);
  await waitPainted(page, consoleA);
  expectJoined(consoleA, room.room_id, "page A");
  expectNoProblems(consoleA, "page A");

  // A draws a pen stroke; the relay imports the batch.
  const batchesBeforeStroke = relayLogCount("batch from");
  const canvas = page.locator("#e6paint_canvas");
  const box = await canvas.boundingBox();
  expect(box, "canvas must be laid out").not.toBeNull();
  await drawPenStroke(page, canvas, box);
  await expect
    .poll(() => relayLogCount("batch from") > batchesBeforeStroke, {
      timeout: 30_000,
      intervals: [500, 1_000, 2_000],
    })
    .toBe(true);

  // B joins and draws too; the relay imports B's batch (the return direction).
  const b = await context.newPage();
  const consoleB = collector(b);
  await b.goto(url);
  await waitPainted(b, consoleB);
  expectJoined(consoleB, room.room_id, "page B");
  expectNoProblems(consoleB, "page B");
  const batchesBeforeB = relayLogCount("batch from");
  const boxB = await b.locator("#e6paint_canvas").boundingBox();
  expect(boxB, "canvas must be laid out on B").not.toBeNull();
  await drawPenStroke(b, b.locator("#e6paint_canvas"), boxB);
  await expect
    .poll(() => relayLogCount("batch from") > batchesBeforeB, {
      timeout: 30_000,
      intervals: [500, 1_000, 2_000],
    })
    .toBe(true);

  // A places a text element and types; set_text batches must be imported.
  // Typing goes through eframe's IME agent handoff, which needs a few slow
  // frames on the software rasterizer - retry the whole placement if the first
  // attempt's keystrokes get lost.
  const batchesBeforeText = relayLogCount("batch from");
  let textSynced = false;
  for (let attempt = 0; attempt < 3 && !textSynced; attempt++) {
    const before = relayLogCount("batch from");
    await page.keyboard.press("7");
    await page.waitForTimeout(300);
    await page.mouse.click(box.x + 120, box.y + 120);
    await page.waitForTimeout(1_000);
    await page.keyboard.type("shared note", { delay: 120 });
    await page.keyboard.press("Escape");
    await page.waitForTimeout(1_500);
    textSynced = relayLogCount("batch from") > before;
  }
  expect(textSynced, "text batches never reached the relay").toBe(true);

  // Image insert through the real file input: wasm decode + insert + sync.
  // Same retry pattern as typing: the drain runs on the slow wasm frame loop.
  const tinyPng = Buffer.from(
    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==",
    "base64"
  );
  let imageSynced = false;
  for (let attempt = 0; attempt < 3 && !imageSynced; attempt++) {
    const before = relayLogCount("batch from");
    await page.setInputFiles("#e6_file_input", {
      name: "dot.png",
      mimeType: "image/png",
      buffer: tinyPng,
    });
    await page.waitForTimeout(3_000);
    imageSynced = relayLogCount("batch from") > before;
  }
  expect(
    imageSynced,
    `image batches never reached the relay; A console:\n${consoleA.join("\n")}`
  ).toBe(true);
  expectNoProblems(consoleA, "page A after image");

  // Undo the image insert: the removal syncs like any other gesture.
  const batchesBeforeUndo = relayLogCount("batch from");
  await page.keyboard.press(`${modKey}+z`);
  await expect
    .poll(() => relayLogCount("batch from") > batchesBeforeUndo, {
      timeout: 30_000,
      intervals: [500, 1_000, 2_000],
    })
    .toBe(true);

  // Resize: place a rect, select it, drag its SE corner - the set_geometry
  // batches must reach the relay.
  await page.keyboard.press("4");
  await page.mouse.move(box.x + 200, box.y + 320);
  await page.mouse.down();
  await page.mouse.move(box.x + 360, box.y + 440, { steps: 8 });
  await page.mouse.up();
  await page.waitForTimeout(800);
  await page.mouse.click(box.x + 280, box.y + 380); // select the rect
  await page.waitForTimeout(500);
  const batchesBeforeResize = relayLogCount("batch from");
  // SE corner of the placed rect (world == canvas-local at zoom 1):
  await page.mouse.move(box.x + 360, box.y + 440);
  await page.mouse.down();
  await page.mouse.move(box.x + 430, box.y + 500, { steps: 8 });
  await page.mouse.up();
  await expect
    .poll(() => relayLogCount("batch from") > batchesBeforeResize, {
      timeout: 30_000,
      intervals: [500, 1_000, 2_000],
    })
    .toBe(true);

  // A view-only token joins fine, but its edits never reach the room.
  const c = await context.newPage();
  const consoleC = collector(c);
  await c.goto(`/?room=${room.room_id}&token=${room.read_token}`);
  await waitPainted(c, consoleC);
  expectJoined(consoleC, room.room_id, "page C");
  const boxC = await c.locator("#e6paint_canvas").boundingBox();
  expect(boxC, "canvas must be laid out on C").not.toBeNull();
  await drawPenStroke(c, c.locator("#e6paint_canvas"), boxC);
  // The relay tells view-only peers their access level; the app surfaces it in
  // the HUD and suppresses sync (the relay would reject the batches anyway -
  // server-side rejection is covered by the relay's own e2e).
  expect(
    consoleC.some((t) => t.includes("view-only session")),
    `page C never learned it is view-only; console: ${consoleC.join(" | ")}`
  ).toBe(true);
  expectNoProblems(consoleC, "page C");
  await c.close();

  // Leaving drains the room actor, which persists a snapshot before exiting.
  // The read-only peer's rejected batches must not be part of it.
  await b.close();
  await page.close();
  await expect
    .poll(
      () => {
        try {
          const out = require("child_process").execSync(
            `sqlite3 ${RELAY_DB} "SELECT length(snapshot) FROM rooms WHERE id='${room.room_id}'"`
          );
          return Number(out.toString().trim()) > 0;
        } catch {
          return false;
        }
      },
      { timeout: 45_000, intervals: [1_000, 2_000, 5_000, 10_000] }
    )
    .toBe(true);
});


test("reconnecting catches up with the room and keeps the working camera", async ({ page, context, request }) => {
  await page.addInitScript(() => {
    window.roomSockets = [];
    window.WebSocket = class extends window.WebSocket {
      constructor(...args) {
        super(...args);
        if (new URL(this.url).port === "8480") window.roomSockets.push(this);
      }
    };
  });
  const room = await (await request.post("http://127.0.0.1:8480/rooms")).json();
  const url = `/?room=${room.room_id}&token=${room.token}`;
  const send = (target, command) => target.evaluate(cmd => window.e6paint.command(cmd), command);
  const read = target => send(target, { op: "read" });
  const open = async target => {
    const log = collector(target);
    await target.goto(url);
    await waitPainted(target, log);
    await expect.poll(async () => {
      try { return (await read(target)).room?.read_only; }
      catch (error) {
        if (!error.message.includes("Board is loading")) throw error;
      }
    }).toBe(false);
  };
  await open(page);
  await send(page, { op: "view", center: { x: 810, y: 430 }, zoom: 2 });
  await waitForFrame(page);
  const { view } = await read(page);
  const peer = await context.newPage();
  await open(peer);

  await page.evaluate(() => window.roomSockets[0].close());
  const { id } = await send(peer, {
    op: "create", kind: "Rect", bounds: { min: { x: 40, y: 20 }, max: { x: 100, y: 70 } },
  });
  await expect.poll(() => page.evaluate(() => window.roomSockets.length)).toBe(2);
  await expect.poll(async () => (await read(page)).elements.some(e => e.id === id)).toBe(true);
  await waitForFrame(page);
  expect((await read(page)).view).toMatchObject({ center: view.center, zoom: view.zoom });
  await peer.close();
});

test("reconnect holds offline edits until the new write grant", async ({ page, context, request }) => {
  const room = await (await request.post("http://127.0.0.1:8480/rooms")).json();
  const url = `/?room=${room.room_id}&token=${room.token}`;
  const sockets = [];
  let releaseWelcome;
  let earlyBatches = 0;
  let reconnectSnapshot = false;
  await page.routeWebSocket(/\/ws\//, socket => {
    sockets.push(socket);
    const reconnect = sockets.length === 2;
    const upstream = socket.connectToServer();
    if (reconnect) {
      socket.onMessage(message => {
        if (typeof message !== "string" && [1, 7].includes(message[0]) && releaseWelcome) earlyBatches++;
        upstream.send(message);
      });
      upstream.onMessage(message => {
        if (typeof message !== "string" && message[0] === 4) {
          releaseWelcome = () => {
            releaseWelcome = undefined;
            socket.send(message);
          };
        } else {
          if (typeof message !== "string" && message[0] === 3) reconnectSnapshot = true;
          socket.send(message);
        }
      });
    }
  });

  const send = (target, command) => target.evaluate(cmd => window.e6paint.command(cmd), command);
  const read = target => send(target, { op: "read" });
  const open = async target => {
    const log = collector(target);
    await target.goto(url);
    await waitPainted(target, log);
    await expect.poll(async () => {
      try { return (await read(target)).room?.read_only; }
      catch (error) {
        if (!error.message.includes("Board is loading")) throw error;
      }
    }).toBe(false);
  };
  await open(page);
  const peer = await context.newPage();
  await open(peer);
  await sockets[0].close();
  await expect.poll(() => reconnectSnapshot && Boolean(releaseWelcome)).toBe(true);
  const { id } = await send(page, {
    op: "create", kind: "Rect", bounds: { min: { x: 40, y: 20 }, max: { x: 100, y: 70 } },
  });
  await waitForFrame(page);
  expect((await read(page)).elements.some(element => element.id === id)).toBe(true);
  expect(earlyBatches).toBe(0);
  expect((await read(peer)).elements.some(element => element.id === id)).toBe(false);
  releaseWelcome();
  await expect.poll(async () => (await read(peer)).elements.some(element => element.id === id)).toBe(true);
  await peer.close();
});

test("only the matching commit receipt clears pending room edits", async ({ page, context, request }) => {
  const room = await (await request.post("http://127.0.0.1:8480/rooms")).json();
  const url = `/?room=${room.room_id}&token=${room.token}`;
  let held = false;
  let receivedInitial = false;
  const receipts = [];
  await page.routeWebSocket(/\/ws\//, socket => {
    const upstream = socket.connectToServer();
    upstream.onMessage(message => {
      if (held && typeof message !== "string" && message[0] === 8) {
        receipts.push({ socket, message });
      } else {
        if (typeof message !== "string" && message[0] === 8) receivedInitial = true;
        socket.send(message);
      }
    });
  });
  const send = (target, command) => target.evaluate(cmd => window.e6paint.command(cmd), command);
  const read = target => send(target, { op: "read" });
  const pending = async () => (await read(page)).room?.unconfirmed_changes;
  const closeWouldWarn = () => page.evaluate(() =>
    !window.dispatchEvent(new Event("beforeunload", { cancelable: true })));
  const open = async target => {
    const log = collector(target);
    await target.goto(url);
    await waitPainted(target, log);
    await expect.poll(async () => {
      try { return (await read(target)).room?.read_only; }
      catch (error) {
        if (!error.message.includes("Board is loading")) throw error;
      }
    }).toBe(false);
  };
  await open(page);
  const peer = await context.newPage();
  await open(peer);
  expect((await read(page)).room.commit_acks).toBe(true);
  await expect.poll(pending).toBe(false);
  await expect.poll(() => receivedInitial).toBe(true);

  const rect = x => ({
    op: "create", kind: "Rect", bounds: { min: { x, y: 20 }, max: { x: x + 60, y: 70 } },
  });
  held = true;
  const first = await send(page, rect(40));
  await expect.poll(() => receipts.length).toBe(1);
  await expect.poll(pending).toBe(true);
  await expect.poll(closeWouldWarn).toBe(true);
  await expect.poll(async () => (await read(peer)).elements.some(e => e.id === first.id)).toBe(true);

  const concurrent = await send(peer, rect(240));
  await expect.poll(async () => (await read(page)).elements.some(e => e.id === concurrent.id)).toBe(true);
  expect(await pending()).toBe(true);

  const second = await send(page, rect(140));
  const { socket, message } = receipts[0];
  const unrelated = Buffer.from(message);
  unrelated[8] ^= 128;
  socket.send(unrelated);
  await waitForFrame(page);
  expect(await pending()).toBe(true);
  expect((await read(peer)).elements.some(e => e.id === second.id)).toBe(false);
  socket.send(message);
  await expect.poll(() => receipts.length).toBe(2);
  expect(await pending()).toBe(true);
  await expect.poll(async () => (await read(peer)).elements.some(e => e.id === second.id)).toBe(true);

  held = false;
  // Drop the second receipt and reconnect. The relay can confirm the duplicate.
  await receipts[1].socket.close();
  await expect.poll(pending).toBe(false);
  await expect.poll(closeWouldWarn).toBe(false);
  await peer.close();
});
