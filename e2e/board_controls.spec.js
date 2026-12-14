const { test, expect } = require("@playwright/test");
const { collector, waitPainted } = require("./helpers");

test.use({
  viewport: { width: 1360, height: 840 },
  launchOptions: {
    headless: false,
    args: ["--enable-unsafe-webgpu", "--force-device-scale-factor=1"],
  },
});

test("infinite panning, zoom and presentation preserve the working view", async ({ page }) => {
  const lines = collector(page);
  await page.goto("/");
  await waitPainted(page, lines);
  const announcement = page.locator("#e6-live-region");
  const canvas = page.locator("#e6paint_canvas");
  await expect(announcement).toHaveText(/^[1-9]\d* elements on the board/, { timeout: 45000 });
  const move = async (x, y, cursor) => {
    await page.mouse.move(x, y);
    await expect(canvas).toHaveCSS("cursor", cursor);
  };
  await page.mouse.click(760, 92);
  await page.keyboard.press("4");
  await move(520, 200, "crosshair");
  await page.mouse.down();
  await page.mouse.move(680, 420, { steps: 12 });
  await page.mouse.up();
  await expect(announcement).toHaveText(/1 element selected$/);
  await move(678, 418, "nwse-resize");

  // Zoom around the centre handle, then pan away from all content.
  await page.mouse.click(1242, 806);
  await move(678, 418, "nwse-resize");
  await page.keyboard.down("Space");
  await move(700, 420, "grab");
  await page.mouse.down();
  await page.mouse.move(900, 520, { steps: 10 });
  await page.mouse.up();
  await page.keyboard.up("Space");
  await move(878, 518, "nwse-resize");
  await page.mouse.click(1234, 36);
  await expect(announcement).toHaveText("Presenting frame 1 of 3");
  await page.keyboard.press("ArrowRight");
  await expect(announcement).toHaveText("Presenting frame 2 of 3");
  await page.keyboard.press("ArrowLeft");
  await expect(announcement).toHaveText("Presenting frame 1 of 3");
  await page.keyboard.press("Escape");
  await expect(announcement).toHaveText(/1 element selected$/);
  await move(878, 518, "nwse-resize");
  await page.mouse.wheel(0, 4000);
  await expect(canvas).toHaveCSS("cursor", "default");
  await page.mouse.click(1278, 804);
  await move(678, 418, "nwse-resize");
  const before = parseInt(await announcement.textContent(), 10);
  await page.mouse.move(37, 350);
  await page.mouse.down();
  await page.mouse.move(550, 265, { steps: 18 });
  await page.mouse.up();
  await expect(announcement).toHaveText(
    `${before + 1} elements on the board, 1 element selected`
  );
  expect(lines.filter(line => line.includes("panicked"))).toEqual([]);
});

test("Share creates a live room from a local board and copies working links", async ({
  page, context,
}) => {
  // Capture the browser API call without overwriting the user's system clipboard.
  await page.addInitScript(() => {
    window.copiedLinks = [];
    navigator.clipboard.writeText = async (value) => window.copiedLinks.push(value);
  });
  const lines = collector(page);
  await page.goto("/");
  await waitPainted(page, lines);
  const announcement = page.locator("#e6-live-region");
  await expect(announcement).toHaveText(/^[1-9]\d* elements on the board/);
  const count = parseInt(await announcement.textContent(), 10);
  const share = async (itemY) => {
    await page.mouse.move(1307, 37);
    await expect(page.locator("#e6paint_canvas")).toHaveCSS("cursor", "pointer");
    await page.mouse.click(1307, 37);
    // egui measures the popup in one frame and places its controls on the next.
    await page.evaluate(() => new Promise(resolve =>
      requestAnimationFrame(() => requestAnimationFrame(() => requestAnimationFrame(resolve)))
    ));
    await page.mouse.click(1210, itemY);
  };
  await share(77);
  await expect.poll(() => page.evaluate(() => window.copiedLinks.length), {
    timeout: 15000,
  }).toBe(1);
  const edit = new URL(await page.evaluate(() => window.copiedLinks[0]));
  expect(edit.searchParams.get("room")).toBeTruthy();
  expect(edit.searchParams.get("token")).toBeTruthy();
  await share(110);
  await expect.poll(() => page.evaluate(() => window.copiedLinks.length)).toBe(2);
  const view = new URL(await page.evaluate(() => window.copiedLinks[1]));
  expect(view.searchParams.get("room")).toEqual(edit.searchParams.get("room"));
  expect(view.searchParams.get("token")).not.toEqual(edit.searchParams.get("token"));

  expect(await page.evaluate(async () =>
    (await window.e6paint.command({ op: "room_link", view: true })).url)).toBe(view.href);
  const guest = await context.newPage();
  const guestLines = collector(guest);
  await guest.goto(view.href);
  await waitPainted(guest, guestLines);
  await expect(guest.locator("#e6-live-region")).toHaveText(
    `${count} elements on the board, nothing selected`
  );
  await expect.poll(() => guestLines.some(line => line.includes("view-only session"))).toBe(true);
  await expect(guest.evaluate(() => window.e6paint.command({ op: "rename", title: "Denied" })))
    .rejects.toThrow("Read-only board");
});

test("an unreadable local snapshot survives edits in the recovery session", async ({ page }) => {
  await page.route("**/seed-storage", route =>
    route.fulfill({ contentType: "text/html", body: "<title>Storage test</title>" })
  );
  await page.goto("/seed-storage");
  await page.evaluate(async () => {
    const root = await navigator.storage.getDirectory();
    const file = await root.getFileHandle("board.e6p", { create: true });
    const output = await file.createWritable();
    await output.write("damaged snapshot");
    await output.close();
  });
  const lines = collector(page);
  await page.goto("/");
  await waitPainted(page, lines);
  await page.mouse.click(720, 340);
  await page.keyboard.press("4");
  await page.mouse.click(865, 425);
  await expect(page.locator("#e6-live-region")).toHaveText(
    "1 element on the board, 1 element selected"
  );
  await page.reload();
  await expect(page.locator("#e6-live-region")).toHaveText(/0 elements on the board/);
  const bytes = await page.evaluate(async () => {
    const root = await navigator.storage.getDirectory();
    const handle = await root.getFileHandle("board.e6p");
    return (await handle.getFile()).text();
  });
  expect(bytes).toBe("damaged snapshot");
});

test("the browser API and canvas share diagram edits, navigation and playback", async ({ page }) => {
  const lines = collector(page);
  await page.goto("/");
  await waitPainted(page, lines);
  await expect(page.locator("#e6-live-region")).toHaveText(/^[1-9]\d* elements/, { timeout: 45000 });
  const call = (body) => page.evaluate((cmd) => window.e6paint.command(cmd), body);
  const read = () => call({ op: "read" });
  await call({ op: "view", center: { x: 6000, y: 500 }, zoom: 1 });
  await call({ op: "settings", reduced_motion: true, minimap: true });
  await page.mouse.click(37, 350);
  await expect.poll(async () => (await read()).panel).toBe("Shapes");
  await page.mouse.click(261, 257);
  await expect.poll(async () => (await read()).settings.form).toBe("Diamond");
  await page.mouse.move(400, 310);
  await page.mouse.down();
  await page.mouse.move(560, 410, { steps: 10 });
  await page.mouse.up();
  await expect.poll(async () => (await read()).selection.length).toBe(1);
  const id = (await read()).selection[0];
  const element = async (id) => (await read()).elements.find((e) => e.id === id);
  expect((await element(id)).diagram.form).toBe("Diamond");
  await page.keyboard.press("Enter");
  await expect.poll(async () => (await read()).editing).toBe(id);
  await page.keyboard.type("Proceed?", { delay: 40 });
  await page.keyboard.press("Enter");
  await expect.poll(async () => (await element(id)).text).toBe("Proceed?");
  await expect.poll(async () => (await read()).editing).toBeNull();

  // Click the right connection handle. A new node and attached arrow appear together.
  await page.mouse.click(579, 360);
  await expect.poll(async () => (await read()).selection[0]).not.toBe(id);
  const state = await read();
  const copy = state.selection[0];
  const line = state.elements.find((e) => e.diagram.anchors[0]?.id === id);
  expect(line.diagram.anchors[1].id).toBe(copy);
  await call({ op: "label", id: line.id, text: "Yes" });
  await call({ op: "geometry", id: copy, bounds: { min: { x: 6200, y: 600 }, max: { x: 6400, y: 700 } } });
  expect((await element(line.id)).points[1]).toEqual({ x: 6200, y: 650 });
  await page.mouse.click(1125, 689);
  await expect.poll(async () => (await read()).view.center.x).toBeLessThan(2500);
  const working = (await read()).view;
  await call({ op: "toolbar", command: "Overview" });
  await expect.poll(async () => (await read()).presentation.overview).toBe(true);
  await page.keyboard.press("End");
  await expect.poll(async () => (await read()).presentation.index).toBe(state.presentation.path.length - 1);
  await page.keyboard.press("Escape");
  await expect.poll(async () => (await read()).view).toEqual(working);

  await call({ op: "view", center: { x: 9000, y: 100 }, zoom: 1 });
  await page.mouse.click(550, 250, { button: "right" });
  await page.evaluate(() => new Promise(resolve =>
    requestAnimationFrame(() => requestAnimationFrame(() => requestAnimationFrame(resolve)))
  ));
  await page.mouse.click(604, 267);
  await expect.poll(async () => (await read()).editing).not.toBeNull();
  const note = await element((await read()).editing);
  expect(note.kind).toBe("Sticky");
  expect(note.bounds.min).toEqual({ x: 8870, y: -70 });
});

test("the opt-in bridge targets the active browser board", async ({ page }) => {
  const { spawn, execFile } = require("node:child_process");
  const { once } = require("node:events");
  const { promisify } = require("node:util");
  const server = require("node:net").createServer();
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  const port = server.address().port;
  server.close();
  await once(server, "close");
  const token = require("node:crypto").randomBytes(32).toString("hex");
  const env = { ...process.env, E6PAINT_PORT: String(port), E6PAINT_API_TOKEN: token };
  const bin = "target/debug/e6-app";
  const bridge = spawn(bin, ["bridge"], { env });
  const errors = [];
  bridge.stderr.on("data", (chunk) => errors.push(String(chunk)));
  try {
    await expect.poll(() => errors.join("")).toContain("listening on");
    const lines = collector(page);
    await page.goto("/");
    await waitPainted(page, lines);
    await expect(page.locator("#e6-live-region")).toHaveText(/^[1-9]\d* elements/);
    await page.evaluate(async ({ port, token }) => {
      window.disconnectBoard = await window.e6paint.attach(port, token);
    }, { port, token });
    const call = async (command) => JSON.parse((await promisify(execFile)(
      bin, ["call", JSON.stringify(command)], { env }
    )).stdout);
    await call({ op: "rename", title: "Command test" });
    expect(await page.evaluate(async () => (await window.e6paint.command({ op: "read" })).title))
      .toBe("Command test");
    const png = await page.evaluate(async () =>
      (await window.e6paint.command({ op: "export", format: "png" })).base64.slice(0, 12));
    expect(png).toMatch(/^iVBORw0KGgo/);
    await page.mouse.click(1068, 806);
    await expect.poll(async () => (await call({ op: "read" })).settings.minimap).toBe(true);
    await page.evaluate(() => window.disconnectBoard());
  } finally {
    if (bridge.kill()) await once(bridge, "exit");
  }
});

test("format a note while editing and present an editable diagram", async ({ page }) => {
  const { modKey } = require("./helpers");
  const lines = collector(page);
  await page.goto("/");
  await waitPainted(page, lines);
  await expect(page.locator("#e6-live-region")).toHaveText(/^25 elements/);
  const call = cmd => page.evaluate(cmd => window.e6paint.command(cmd), cmd);
  const read = () => call({ op: "read" });
  await call({ op: "settings", reduced_motion: true });
  const initial = await read();
  const note = initial.elements.find(e => e.kind === "Sticky");
  const getNote = async () => (await read()).elements.find(e => e.id === note.id);
  expect(note.diagram.typography.auto_fit).toBe(true);
  await page.mouse.click(230, 440);
  await expect.poll(async () => (await read()).selection).toEqual([note.id]);
  await page.keyboard.press("Enter");
  await expect.poll(async () => (await read()).editing).toBe(note.id);
  await page.keyboard.press(modKey + "+b");
  await expect.poll(async () => (await getNote()).diagram.typography.bold).toBe(true);
  await page.keyboard.press(modKey + "+a");
  await page.keyboard.type("Release");
  await page.keyboard.press("Shift+Enter");
  await page.keyboard.type("plan");
  await expect.poll(async () => (await getNote()).text).toBe("Release\nplan");
  await page.keyboard.press("Escape");
  await expect.poll(async () => (await read()).editing).toBeNull();
  await page.mouse.click(217, 330);
  await page.evaluate(() => new Promise(resolve =>
    requestAnimationFrame(() => requestAnimationFrame(() => requestAnimationFrame(resolve)))
  ));
  await page.keyboard.press("Escape");
  await expect.poll(async () => (await read()).selection).toEqual([note.id]);
  await call({ op: "toolbar", command: { FontSize: 22 } });
  expect((await getNote()).diagram.typography.auto_fit).toBe(false);
  await page.mouse.click(37, 228);
  await expect.poll(async () => (await read()).panel).toBe("Library");
  await page.mouse.click(202, 292);
  await expect.poll(async () => (await read()).presentation.path.length).toBe(4);
  const diagram = await read();
  const edges = diagram.elements.filter(e => e.kind === "Connector");
  expect(edges.map(e => e.text)).toEqual(["", "Yes", "No"]);
  expect(edges.every(e => e.diagram.anchors.every(Boolean))).toBe(true);
  await call({ op: "toolbar", command: { BeginPresentation: 3 } });
  await page.keyboard.press("PageUp");
  await expect.poll(async () => (await read()).presentation.index).toBe(2);
  await page.keyboard.press("PageDown");
  await expect.poll(async () => (await read()).presentation.index).toBe(3);
  await page.keyboard.press("Escape");
  await expect.poll(async () => (await read()).view).toEqual(diagram.view);
});
