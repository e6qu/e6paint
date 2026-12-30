const { test, expect } = require("@playwright/test");
const { collector, waitPainted, waitForFrame } = require("./helpers");

test.use({
  viewport: { width: 1360, height: 840 },
  launchOptions: {
    headless: false,
    args: [
      "--force-device-scale-factor=1",
      ...(process.env.E6PAINT_RELEASE_E2E === "1"
        ? ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"]
        : []),
    ],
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
    await canvas.hover({ position: { x, y }, steps: 4 });
    await expect(canvas).toHaveCSS("cursor", cursor);
  };
  await page.mouse.click(760, 92);
  await page.keyboard.press("4");
  await move(520, 200, "crosshair");
  await page.mouse.down();
  await waitForFrame(page);
  await page.mouse.move(680, 420, { steps: 12 });
  await waitForFrame(page);
  await page.mouse.up();
  await expect(announcement).toHaveText(/1 element selected$/);
  // Drawing to the viewport center keeps this corner fixed during zoom.
  const { elements, selection, view } = await page.evaluate(() => window.e6paint.command({ op: "read" }));
  const shape = elements.find(e => e.id === selection[0]);
  expect(shape.kind).toBe("Rect");
  expect(shape.bounds.max.x).toBeCloseTo(view.center.x, 1);
  expect(shape.bounds.max.y).toBeCloseTo(view.center.y, 1);
  await move(678, 418, "nwse-resize");

  // Zoom around the centre handle, then pan away from all content.
  await page.mouse.click(1286, 806);
  await move(678, 418, "nwse-resize");
  await page.keyboard.down("Space");
  await move(700, 420, "grab");
  await page.mouse.down();
  await page.mouse.move(900, 520, { steps: 10 });
  await page.mouse.up();
  await page.keyboard.up("Space");
  await move(878, 518, "nwse-resize");
  await page.mouse.click(1288, 36);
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
  await page.mouse.click(1323, 804);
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
  // The canvas is a single DOM element. Wait for each egui hit target to
  // respond to movement, including the menu's first layout after opening.
  const canvas = page.locator("#e6paint_canvas");
  const activate = async (x, y) => {
    await canvas.hover({ position: { x, y }, steps: 4 });
    await expect(canvas).toHaveCSS("cursor", "pointer");
    await page.mouse.click(x, y);
  };
  const share = async (itemY) => {
    await activate(1324, 37);
    await canvas.hover({ position: { x: 1130, y: 120 } });
    await expect(canvas).toHaveCSS("cursor", "default");
    await activate(1210, itemY);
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
  await expect(page.evaluate(() => window.e6paint.command({ op: "reset_local", confirm: true })))
    .rejects.toThrow("Cannot reset local data");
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
  await guest.evaluate(() => window.e6paint.command({ op: "settings", dark: true }));
  expect(await guest.evaluate(async () => (await window.e6paint.command({ op: "read" })).settings.dark)).toBe(true);
  expect(await page.evaluate(async () => (await window.e6paint.command({ op: "read" })).settings.dark)).toBe(false);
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

test("an OPFS access error containing NotFoundError never seeds a new board", async ({ page }) => {
  await page.addInitScript(() => {
    const { getFileHandle } = FileSystemDirectoryHandle.prototype;
    FileSystemDirectoryHandle.prototype.getFileHandle = function (name, options) {
      if (name === "board.e6p") {
        return Promise.reject(new DOMException("Test message contains NotFoundError", "NotAllowedError"));
      }
      return getFileHandle.call(this, name, options);
    };
  });

  const lines = collector(page);
  await page.goto("/");
  await waitPainted(page, lines);
  await expect.poll(async () => {
    try {
      return (await page.evaluate(() => window.e6paint.command({ op: "read" }))).elements;
    } catch (error) {
      if (!error.message.includes("Board is loading")) throw error;
    }
  }).toEqual([]);
});

test("a missing demo copy stays missing until explicitly reset", async ({ page }) => {
  const copy = "d1f00000-0000-4000-8000-000000000001";
  const send = request => page.evaluate(cmd => window.e6paint.command(cmd), request);
  const localFiles = () => page.evaluate(async () => {
    const directory = await navigator.storage.getDirectory();
    const names = [];
    for await (const name of directory.keys()) names.push(name);
    return names;
  });
  const lines = collector(page);
  await page.goto(`/?draft=${copy}#board`);
  await waitPainted(page, lines);
  await expect.poll(async () => {
    try { return (await send({ op: "read" })).elements; }
    catch (error) {
      if (!error.message.includes("Board is loading")) throw error;
    }
  }).toEqual([]);

  await send({ op: "create", kind: "Rect", bounds: { min: { x: 10, y: 10 }, max: { x: 70, y: 80 } } });
  await expect.poll(async () => (await send({ op: "read" })).authoring.copy_saving).toBe(false);
  expect(await localFiles()).not.toContain(`draft-${copy}.e6p`);

  await send({ op: "reset_local", confirm: true });
  await expect.poll(localFiles).toContain(`draft-${copy}.e6p`);
  await expect.poll(async () => (await send({ op: "read" })).authoring.copy_saving).toBe(false);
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
  await expect.poll(async () => (await read()).tool).toBe("Rect");
  expect((await read()).panel).toBeNull();
  await page.mouse.move(432, 91);
  await expect(page.locator("#e6paint_canvas")).toHaveCSS("cursor", "pointer");
  await page.mouse.click(432, 91);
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
  await expect.poll(async () => (await read()).elements.length).toBe(state.elements.length + 1);
  const placed = await read();
  expect(placed.editing).toBeNull();
  const note = await element(placed.selection[0]);
  expect(note).toMatchObject({ kind: "Sticky", text: "" });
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
  const bin = process.env.E6PAINT_RELEASE_E2E === "1"
    ? process.env.E6PAINT_DESKTOP_BIN
    : "target/debug/e6paint-desktop";
  if (!bin) throw new Error("Set E6PAINT_DESKTOP_BIN to the packaged desktop executable");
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
    await page.mouse.click(1112, 806);
    await expect.poll(async () => (await call({ op: "read" })).settings.minimap).toBe(true);
    const mcp = async (name, args) => {
      const response = await page.request.post(`http://127.0.0.1:${port}/mcp`, {
        headers: {
          Authorization: `Bearer ${token}`,
          Accept: "application/json, text/event-stream",
          "MCP-Protocol-Version": "2026-07-28",
          "Mcp-Method": "tools/call",
          "Mcp-Name": name,
        },
        data: {
          jsonrpc: "2.0", id: 1, method: "tools/call",
          params: {
            name, arguments: args,
            _meta: {
              "io.modelcontextprotocol/protocolVersion": "2026-07-28",
              "io.modelcontextprotocol/clientInfo": { name: "test", version: "1" },
              "io.modelcontextprotocol/clientCapabilities": {},
            },
          },
        },
      });
      const { result } = await response.json();
      expect(result.isError).toBe(false);
      return result;
    };
    const { structuredContent: state } = await mcp("board_read", {});
    const sticky = state.elements.find(e => e.kind === "Sticky");
    await mcp("board_select", { ids: [sticky.id] });
    const shot = await mcp("board_screenshot", {});
    const [image] = shot.content;
    expect(image.type).toBe("image");
    expect(image.mimeType).toBe("image/png");
    expect(shot.structuredContent).toMatchObject({
      scope: "editor", width: 1360, height: 840, selection: [sticky.id],
    });
    const bytes = Buffer.from(image.data, "base64");
    expect(bytes.readUInt32BE(16)).toBe(1360);
    expect(bytes.readUInt32BE(20)).toBe(840);
    const { world, zoom } = shot.structuredContent;
    const at = Object.fromEntries(["x", "y"].map(axis => [
      axis, ((sticky.bounds.min[axis] + sticky.bounds.max[axis]) / 2 - world.min[axis]) * zoom,
    ]));
    const hit = await mcp("board_hit_test", { screen: true, at });
    expect(hit.structuredContent.id).toBe(sticky.id);
    await mcp("board_label", { id: hit.structuredContent.id, text: "Captured from MCP" });
    const clean = await mcp("board_screenshot", { scope: "viewport" });
    expect(clean.structuredContent.scope).toBe("viewport");
    expect(clean.content[0].data !== image.data).toBe(true);
    const saved = await promisify(execFile)(bin, ["screenshot", "--viewport", "-"], {
      env, encoding: "buffer", maxBuffer: 8 * 1024 * 1024,
    });
    expect(saved.stdout.equals(Buffer.from(clean.content[0].data, "base64"))).toBe(true);
    expect((await call({ op: "search", query: "captured" })).matches[0].id).toBe(sticky.id);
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
  await page.mouse.click(583, 90);
  await page.evaluate(() => new Promise(resolve =>
    requestAnimationFrame(() => requestAnimationFrame(() => requestAnimationFrame(resolve)))
  ));
  await page.keyboard.press("Escape");
  await expect.poll(async () => (await read()).selection).toEqual([note.id]);
  await call({ op: "toolbar", command: { FontSize: 22 } });
  expect((await getNote()).diagram.typography.auto_fit).toBe(false);
  await page.mouse.click(342, 35);
  await waitForFrame(page);
  await page.mouse.move(379, 120, { steps: 4 });
  await expect(page.locator("#e6paint_canvas")).toHaveCSS("cursor", "pointer");
  await page.mouse.click(379, 120);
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

test("dragging scales the label while the explicitly chosen styles survive reload", async ({ page }) => {
  const lines = collector(page);
  await page.goto("/");
  await waitPainted(page, lines);
  await expect(page.locator("#e6-live-region")).toHaveText(/^[1-9]\d* elements/);
  const call = cmd => page.evaluate(cmd => window.e6paint.command(cmd), cmd);
  const read = () => call({ op: "read" });
  const selected = async () => {
    const { selection, elements } = await read();
    return elements.find(e => e.id === selection[0]);
  };
  await call({ op: "view", center: { x: 6000, y: 500 }, zoom: 1 });
  await call({ op: "create", kind: "Rect", text: "Scale me",
    bounds: { min: { x: 5800, y: 350 }, max: { x: 6000, y: 450 } } });
  const toolbar = command => call({ op: "toolbar", command });
  await toolbar({ Outline: { width: 7, color: 0xff207070 } });
  await toolbar({ FontSize: 24 });
  await toolbar({ Format: { Bold: true } });
  await toolbar({ Panel: { SetColor: 0xffb3dedd } });
  await page.mouse.move(680, 370);
  await expect(page.locator("canvas")).toHaveCSS("cursor", "nwse-resize");
  await page.mouse.down();
  await page.mouse.move(880, 470, { steps: 12 });
  await expect.poll(async () => (await selected()).font_size).toBeCloseTo(48, 0);
  await page.mouse.up();
  expect((await selected()).stroke.width).toBe(7);
  expect((await read()).settings.defaults.font_size).toBe(24);
  await page.reload();
  await expect(page.locator("#e6-live-region")).toHaveText(/^[1-9]\d* elements/);
  await call({ op: "view", center: { x: 9000, y: 500 }, zoom: 1 });
  await page.keyboard.press("4");
  await page.mouse.move(480, 270);
  await expect(page.locator("canvas")).toHaveCSS("cursor", "crosshair");
  await page.mouse.down();
  await page.mouse.move(680, 370, { steps: 8 });
  await page.mouse.up();
  await expect.poll(selected).toMatchObject({
    kind: "Rect", stroke: { width: 7, color: 0xff207070 }, font_size: 24,
    fill: 0xffb3dedd, diagram: { typography: { bold: true } },
  });
});

test("one-click tools place objects and a pinned arrow survives reload", async ({ page }) => {
  const lines = collector(page);
  await page.goto("/");
  await waitPainted(page, lines);
  const ready = () => expect(page.locator("#e6-live-region")).toHaveText(/^[1-9]\d* elements/);
  await ready();
  const call = cmd => page.evaluate(cmd => window.e6paint.command(cmd), cmd);
  const read = () => call({ op: "read" });
  const canvas = page.locator("#e6paint_canvas");
  const place = async (railY, tool, x, y, kind) => {
    await page.mouse.click(37, railY);
    await expect.poll(async () => (await read()).tool).toBe(tool);
    expect((await read()).panel).toBeNull();
    await page.mouse.click(x, y);
    await expect.poll(async () => (await read()).selection.length).toBe(1);
    const { selection, elements } = await read();
    const e = elements.find(item => item.id === selection[0]);
    expect(e.kind).toBe(kind);
    return e;
  };
  await call({ op: "view", center: { x: 6000, y: 500 }, zoom: 1 });
  await place(350, "Rect", 350, 300, "Rect");
  const note = await place(268, "Sticky", 780, 360, "Sticky");
  expect(note.text).toBe("");
  expect((await read()).editing).toBeNull();
  await page.keyboard.press("Enter");
  await expect.poll(async () => (await read()).editing).toBe(note.id);
  await page.keyboard.type("Pinned tools");
  await page.keyboard.press("Escape");
  await page.mouse.click(37, 350);
  await expect.poll(async () => (await read()).tool).toBe("Rect");
  await page.mouse.move(737, 90);
  await expect(canvas).toHaveCSS("cursor", "pointer");
  await page.mouse.click(737, 90);
  await expect.poll(async () => (await read()).tool).toBe("Connector");
  const pins = async () => (await read()).settings.defaults.pins;
  await page.mouse.click(1040, 90);
  await expect.poll(pins).toEqual(["Arrow"]);
  await page.reload();
  await ready();
  await expect.poll(pins).toEqual(["Arrow"]);
  await call({ op: "view", center: { x: 6500, y: 500 }, zoom: 1 });
  const arrow = await place(370, "Connector", 530, 520, "Connector");
  expect(arrow.diagram.tips).toEqual(["None", "Arrow"]);
  await page.mouse.click(37, 370);
  await expect.poll(async () => (await read()).tool).toBe("Connector");
  await page.mouse.move(1040, 90);
  await expect(canvas).toHaveCSS("cursor", "pointer");
  await page.mouse.click(1040, 90);
  await expect.poll(pins).toEqual([]);
});

test("minimap toggles, coexists with panels and captures navigation while drawing", async ({ page }) => {
  const lines = collector(page);
  await page.goto("/");
  await waitPainted(page, lines);
  await expect(page.locator("#e6-live-region")).toHaveText(/^[1-9]\d* elements/);
  const call = cmd => page.evaluate(cmd => window.e6paint.command(cmd), cmd);
  const read = () => call({ op: "read" });
  const enabled = async () => (await read()).settings.minimap;
  const canvas = page.locator("#e6paint_canvas");
  const toggle = async expected => {
    await page.mouse.click(1112, 806);
    await expect.poll(enabled).toBe(expected);
  };
  const initial = await read();
  await call({ op: "settings", reduced_motion: true });
  await toggle(true);
  await page.mouse.click(1150, 806);
  await expect.poll(async () => (await read()).panel).toBe("Layers");
  await page.mouse.move(1219, 690);
  await expect(canvas).toHaveCSS("cursor", "grab");
  await toggle(false);
  await page.mouse.click(37, 350);
  await expect.poll(async () => (await read()).tool).toBe("Rect");
  await toggle(true);
  await page.mouse.click(1286, 806);
  await expect.poll(async () => (await read()).view.zoom).toBeGreaterThan(initial.view.zoom);
  const start = (await read()).view;
  await page.mouse.move(1219, 690);
  await expect(canvas).toHaveCSS("cursor", "grab");
  await page.mouse.down();
  await page.mouse.move(1260, 690, { steps: 8 });
  await page.mouse.up();
  const x = async () => (await read()).view.center.x;
  await expect.poll(x).toBeGreaterThan(start.center.x + 100);
  await page.mouse.click(1150, 690);
  await expect.poll(x).toBeLessThan(start.center.x);
  expect((await read()).view.zoom).toBe(start.zoom);
  await page.mouse.click(1287, 604);
  await expect.poll(async () => (await read()).view.zoom).toBeCloseTo(initial.view.zoom, 3);
  await page.mouse.click(1322, 604);
  await expect.poll(enabled).toBe(false);
  await page.mouse.move(1219, 690);
  await expect(canvas).toHaveCSS("cursor", "crosshair");
  expect((await read()).elements.length).toBe(initial.elements.length);
});

test("align text from the toolbar, preserve preferences and confirm a local reset", async ({ page }) => {
  const lines = collector(page);
  await page.goto("/");
  await waitPainted(page, lines);
  const call = cmd => page.evaluate(cmd => window.e6paint.command(cmd), cmd);
  const read = () => call({ op: "read" });
  const canvas = page.locator("#e6paint_canvas");
  const click = async (x, y) => {
    await page.mouse.move(x, y);
    await expect(canvas).toHaveCSS("cursor", "pointer");
    await page.mouse.click(x, y);
  };
  const count = async n => expect(page.locator("#e6-live-region")).toHaveText(new RegExp("^" + n + " elements?\\b"));
  await count(25);
  await call({ op: "reset_local", confirm: true });
  const { id } = await call({
    op: "create", kind: "Sticky", text: "Align me",
    bounds: { min: { x: 400, y: 220 }, max: { x: 860, y: 470 } },
  });
  await call({ op: "toolbar", command: { FontSize: 36 } });
  const alignment = async () => (await read()).elements.find(e => e.id === id).diagram.typography.align;
  // Measure the first dark glyph on the note, excluding handles and the border.
  const firstInk = () => page.evaluate(async () => {
    const { base64 } = await window.e6paint.command({ op: "screenshot", scope: "editor" });
    const data = Uint8Array.from(atob(base64), c => c.charCodeAt(0));
    const image = await createImageBitmap(new Blob([data], { type: "image/png" }));
    const ctx = new OffscreenCanvas(420, 160).getContext("2d");
    ctx.drawImage(image, -420, -260);
    image.close();
    const pixels = ctx.getImageData(0, 0, 420, 160).data;
    for (let x = 0; x < 420; x++) {
      for (let y = 0; y < 160; y++) {
        if (pixels[4 * (y * 420 + x)] < 100) return x;
      }
    }
    throw new Error("Missing note text");
  });
  let last = -120;
  for (const [x, align] of [[809, "Left"], [842, "Center"], [875, "Right"]]) {
    await click(x, 90);
    await expect.poll(alignment).toBe(align);
    // The rendered frame can lag the document after a toolbar command.
    let ink;
    await expect.poll(async () => {
      ink = await firstInk();
      return ink;
    }).toBeGreaterThan(last + 100);
    last = ink;
  }
  expect((await call({ op: "export", format: "svg" })).svg).toContain('text-anchor="end"');
  await click(1131, 35);
  await expect.poll(async () => (await read()).settings.dark).toBe(true);
  await call({ op: "settings", pen: { width: 10, color: 0xff123456 } });
  await page.reload();
  await count(1);
  expect(await alignment()).toBe("Right");
  expect((await read()).settings).toMatchObject({ dark: true, pen: { width: 10 } });
  const savedSize = () => page.evaluate(async () => {
    const root = await navigator.storage.getDirectory();
    return (await (await root.getFileHandle("board.e6p")).getFile()).size;
  });
  const noteSize = await savedSize();
  await click(1094, 35);
  await page.keyboard.press("Escape");
  await count(1);
  await click(1094, 35);
  await waitForFrame(page);
  await page.mouse.click(631, 462);
  await count(0);
  expect((await read()).settings).toMatchObject({ dark: false, pen: { width: 3 } });
  // The live region updates before the asynchronous empty snapshot reaches disk.
  await expect.poll(savedSize).toBeLessThan(noteSize);
  await page.reload();
  await count(0);
  expect((await read()).can_undo).toBe(false);
});

test("template gallery launches independent decks and interactive zoom paths", async ({page}) => {
  const lines = collector(page);
  await page.goto("/?demo=1");
  await waitPainted(page, lines);
  const api = cmd => page.evaluate(cmd => window.e6paint.command(cmd), cmd);
  const read = () => api({op:"read"});
  const slide = async () => (await read()).presentation.index;
  const click = async (x,y) => {
    await page.mouse.move(x,y,{steps:4});
    await waitForFrame(page);
    await page.mouse.click(x,y,{delay:90});
    await waitForFrame(page);
  };
  await expect.poll(async () => (await read()).panel).toBe("Library");
  expect((await read()).elements).toHaveLength(0);
  await api({op:"settings",reduced_motion:true});
  await click(905,330);
  await expect.poll(slide).toBe(0);
  const pitch = (await read()).presentation.path;
  expect(pitch).toHaveLength(4);
  await click(280,647);
  await expect.poll(slide).toBe(1);
  await click(674,801);
  await expect.poll(async () => Math.round((await read()).presentation.rotation)).toBe(10);
  await page.keyboard.press("ArrowLeft");
  await expect.poll(slide).toBe(0);
  await click(876,801);
  await expect.poll(async () => (await read()).panel).toBe("Library");
  await page.keyboard.press("Escape");
  await expect.poll(slide).toBeNull();
  const map = await api({op:"insert_template", template:"TopicMap",scheme:"Coast",present:true});
  expect((await read()).presentation.path).toEqual(map.frames);
  await click(380,330);
  await expect.poll(slide).toBe(1);
  await click(1010,605);
  await expect.poll(slide).toBe(0);
  await api({op:"toolbar",command:"ExitPresentation"});
  await api({op:"toolbar",command:{BeginPresentation:0}});
  expect((await read()).presentation.path).toEqual(pitch);
  await page.goto("/");
  await expect(page.locator("#e6-live-region")).toHaveText(/^25 elements on the board/, { timeout: 45000 });
});

test("top Help toggles without interrupting the drawing tool", async ({ page }) => {
  const lines = collector(page);
  await page.goto("/");
  await waitPainted(page, lines);
  const state = () => page.evaluate(() => window.e6paint.command({ op: "read" }));
  await state();
  await page.keyboard.press("s");
  await expect.poll(async () => (await state()).tool).toBe("Rect");
  for (const panel of ["Help", null]) {
    await page.mouse.click(947, 36);
    await expect.poll(async () => (await state()).panel).toBe(panel);
    await expect(page).toHaveURL(panel ? /#help$/ : /\/$/);
    expect((await state()).tool).toBe("Rect");
  }
  await page.goBack();
  await expect.poll(async () => (await state()).panel).toBe("Help");
  await page.goForward();
  await expect.poll(async () => (await state()).panel).toBeNull();
  await page.goto("/#help");
  const reload = collector(page);
  await page.reload();
  await waitPainted(page, reload);
  await expect.poll(async () => (await state()).panel).toBe("Help");
});

test("account refresh finds another client's first save without replacing local edits", async ({ page }) => {
  const log = collector(page);
  let revision = 0;
  let checks = 0;
  let bytes;
  await page.route("**/deployment.js", route => route.fulfill({
    contentType: "text/javascript", body: "window.e6paintDeployment = {account:true};",
  }));
  await page.route("**/auth/session", route => route.fulfill({ json: { subject:"alice", username:"Alice" } }));
  await page.route("**/api/account/board", route => {
    const req = route.request();
    expect(req.headers()["e6paint-account-subject"]).toBe("alice");
    const headers = { "e6paint-board-revision": String(revision) };
    if (req.method() === "HEAD") {
      checks++;
      return route.fulfill(revision ? {status:200, headers} : {status:204});
    }
    expect(req.method()).toBe("GET");
    return route.fulfill({status:200, headers, body:bytes, contentType:"application/octet-stream"});
  });
  await page.goto("/?demo=1");
  await waitPainted(page, log);
  await page.locator("#account-user").click();
  const download=page.locator("#account-download");
  await expect(download).toBeDisabled();
  await expect.poll(() => checks).toBeGreaterThan(0);
  const send = cmd => page.evaluate(c => window.e6paint.command(c), cmd);
  bytes=Buffer.from((await send({op:"export",format:"snapshot"})).base64,"base64");
  await send({op:"create",kind:"Rect",bounds:{min:{x:200,y:200},max:{x:280,y:250}}});
  const local=(await send({op:"read"})).elements;
  revision=1;
  await page.evaluate(() => window.dispatchEvent(new Event("focus")));
  await expect(download).toBeEnabled();
  await expect(page.locator("#account-status")).toContainText("available");
  const pending=page.waitForEvent("download");
  await download.click();
  const file=await pending;
  expect(require("node:fs").readFileSync(await file.path())).toEqual(bytes);
  expect((await send({op:"read"})).elements).toEqual(local);
  revision=2;
  await page.evaluate(() => window.dispatchEvent(new Event("focus")));
  await expect(page.locator("#account-status")).toContainText("available");
  expect((await send({op:"read"})).elements).toEqual(local);
});

test("sign out cancels the account menu refresh before it can request a board", async ({ page }) => {
  const log = collector(page);
  await page.route("**/deployment.js", route => route.fulfill({
    contentType: "text/javascript", body: "window.e6paintDeployment = {account:true};",
  }));
  await page.route("**/auth/session", route => route.fulfill({ json: { subject:"alice", username:"Alice" } }));
  await page.route("**/api/account/board", route => route.fulfill({ status:204 }));
  await page.goto("/?demo=1");
  await waitPainted(page, log);
  await page.evaluate(async () => {
    await window.e6paintAccountReady();
    const fetch = window.fetch.bind(window);
    window.fetch = (url, options) => {
      if (url === "/auth/session") {
        window.refreshSignal = options.signal;
        return new Promise(resolve => {
          window.finishSession = () => resolve(Response.json({ subject:"alice", username:"Alice" }));
        });
      }
      if (url === "/api/account/board") window.lateBoardRequest = true;
      return fetch(url, options);
    };
    document.querySelector("#account-menu form").addEventListener("submit", event => event.preventDefault());
  });
  await page.locator("#account-user").click();
  await page.waitForFunction(() => window.finishSession !== undefined);
  await page.locator("[data-shauth-sign-out]").click();
  const outcome = await page.evaluate(async () => {
    window.finishSession();
    await new Promise(resolve => setTimeout(resolve, 0));
    return { cancelled: window.refreshSignal.aborted, late: !!window.lateBoardRequest };
  });
  expect(outcome).toEqual({cancelled:true, late:false});
});

test("the hosted face signs in directly and Project opens the picker in one click", async ({ page }) => {
  const log = collector(page);
  await page.route("**/deployment.js", route => route.fulfill({
    contentType: "text/javascript", body: "window.e6paintDeployment = {account:true};",
  }));
  await page.route("**/auth/session", route => route.fulfill({ status:401 }));
  await page.goto("/?demo=1");
  await waitPainted(page, log);
  const login = page.getByRole("link", { name: "Sign in with Shauth", exact: true });
  await expect(login).toBeVisible();
  await expect(login).toHaveAttribute("title", "Sign in with Shauth");
  await expect(login.locator("img")).toBeVisible();
  await expect(page.locator("#account-user")).toBeHidden();
  await page.keyboard.press("Escape");
  await expect.poll(() => page.evaluate(async () => (await window.e6paint.command({op:"read"})).panel)).toBeNull();
  // Project sits immediately to the left of the account slot.
  await page.mouse.click(1274, 36, {delay:80});
  await expect(page.getByRole("dialog", { name: "Project to a display" })).toBeVisible();
  await page.getByRole("button", { name: "Close", exact: true }).click();
  await page.route("**/auth/login?*", route => route.fulfill({ body: "Shauth" }));
  await login.click();
  expect(new URL(page.url()).searchParams.get("return_to")).toMatch(/^\/\?demo=1/);
});

test("the face menu opens a separate account page and clears expired identity", async ({ page, context }) => {
  let active = true;
  await context.route("**/deployment.js", route => route.fulfill({
    contentType: "text/javascript", body: "window.e6paintDeployment = {account:true};",
  }));
  await context.route("**/auth/session", route => route.fulfill(active
    ? {json:{subject:"alice", username:"Alice", email:"alice@example.org", role:"developer"}}
    : {status:401}));
  await context.route("**/api/account/board", route => {
    expect(route.request().headers()["e6paint-account-subject"]).toBe("alice");
    return route.fulfill({status:200, headers:{"e6paint-board-revision":"3"}, body:"test snapshot"});
  });
  const log = collector(page);
  await page.goto("/?demo=1");
  await waitPainted(page, log);
  await expect(page.locator("#account-login")).toBeHidden();
  const face = page.locator('[data-shauth-user="Alice"]');
  const profile = page.getByRole("link", {name:/My account/});
  await face.click();
  await expect(profile).toHaveAttribute("href", "/me");
  await page.keyboard.press("Escape");
  await expect(profile).toBeHidden();
  await expect(face).toBeFocused();
  await face.click();
  await page.mouse.click(500, 300);
  await expect(profile).toBeHidden();
  await face.click();
  const [me] = await Promise.all([context.waitForEvent("page"), profile.click()]);
  await expect(me).toHaveURL(/\/me\/?$/);
  await expect(me.getByRole("heading", {name:"Alice"})).toBeVisible();
  await expect(me.locator("#account-email")).toHaveText("alice@example.org");
  await expect(me.locator("#account-role")).toContainText("developer");
  await expect(me.locator("#account-revision")).toContainText("Revision 3");
  await expect(me.locator("#account-save, canvas")).toHaveCount(0);
  const [download] = await Promise.all([
    me.waitForEvent("download"), me.getByRole("button", {name:"Download saved board"}).click(),
  ]);
  expect(require("node:fs").readFileSync(await download.path(), "utf8")).toBe("test snapshot");
  active = false;
  for (const tab of [me, page]) {
    await tab.evaluate(() => window.dispatchEvent(new Event("focus")));
    await expect(tab.getByRole("link", {name:"Sign in with Shauth"})).toBeVisible();
    await expect(tab.locator("[data-shauth-user]")).toHaveCount(0);
    await expect(tab.locator("#account")).not.toContainText("Alice");
  }
  await expect(me.locator("#account-login")).toHaveAttribute("href", "/auth/login?return_to=%2Fme");
});

test("the account page stays local when Shauth is disabled", async ({ page }) => {
  const calls = [];
  page.on("request", r => {
    if (/^\/(auth|api)\//.test(new URL(r.url()).pathname)) calls.push(r.url());
  });
  await page.goto("/me");
  await expect(page.getByRole("status")).toContainText("Shauth accounts are unavailable");
  await expect(page.locator("#account")).toBeHidden();
  await expect(page.getByRole("link", {name:"Back to editor"})).toBeVisible();
  expect(calls).toEqual([]);
});

test("starting the editor preserves an open Shauth menu and its focused action", async ({page}) => {
  const log = collector(page);
  await page.route("**/deployment.js", route => route.fulfill({
    contentType:"text/javascript", body:"window.e6paintDeployment = {account:true};",
  }));
  await page.route("**/auth/session", route => route.fulfill({ json:{subject:"alice", username:"Alice"} }));
  await page.route("**/api/account/board", route => route.fulfill({status:204}));
  let resume;
  const paused = new Promise(resolve => { resume = resolve; });
  await page.route("**/*_bg.wasm", async route => {
    await paused;
    await route.continue();
  });
  const signOut = page.locator("[data-shauth-sign-out]");
  try {
    await page.goto("/", {waitUntil:"commit"});
    await page.locator("#account-user").click();
    await expect(signOut).toBeVisible();
    await signOut.focus();
    await expect(page.locator("#startup")).toBeVisible();
  } finally {
    resume();
  }
  await waitPainted(page, log);
  await expect(signOut).toBeFocused();
  await page.route("**/auth/logout", route => route.fulfill({contentType:"text/html", body:"Signed out"}));
  const [logout] = await Promise.all([
    page.waitForRequest("**/auth/logout", {timeout:8000}), signOut.press("Enter", {timeout:8000}),
  ]);
  expect(logout.method()).toBe("POST");
});

test("guest links on static sites reopen only this browser's IndexedDB board", async ({page, browser}) => {
  const calls = [];
  page.on("request", req => {
    if (new URL(req.url()).pathname.startsWith("/api/v1/guest")) calls.push(req.method());
  });
  const ready = p => p.waitForFunction(() => window.e6paint?.command && document.getElementById("startup").hidden);
  const title = p => p.evaluate(async () => (await window.e6paint.command({op:"read"})).title);
  await page.goto("/#guest");
  await page.locator("#guest-start").click();
  await page.waitForFunction(() => window.e6GuestScope?.length === 43);
  await ready(page);
  await page.evaluate(() => window.e6paint.command({op:"rename",title:"Pine wood"}));
  await expect(page.locator("#guest-status")).toContainText("Saved");
  const link = page.url();
  await page.reload();
  await ready(page);
  await expect.poll(() => title(page)).toBe("Pine wood");
  await page.locator("#guest-control").click();
  await expect(page.locator("#guest-mcp")).toBeHidden();
  const other = await browser.newContext();
  try {
    const device = await other.newPage();
    await device.goto(link);
    await expect(device.locator("#guest-status")).toContainText("unavailable in this browser", {timeout: 45000});
  } finally { await other.close(); }
  page.once("dialog", dialog => dialog.accept());
  await page.locator("#guest-delete").click();
  await expect(page).toHaveURL("/");
  await ready(page);
  expect(await title(page)).not.toBe("Pine wood");
  expect(calls).toEqual([]);
});

test("site administrators can filter active workspaces and lose the view on role change", async ({page}) => {
  let role = "admin";
  let calls = 0;
  await page.route("**/deployment.js", route => route.fulfill({
    contentType:"text/javascript", body:"window.e6paintDeployment = {account:true};",
  }));
  await page.route("**/auth/session", route => route.fulfill({ json:{subject:"ada", username:"Ada", role} }));
  await page.route("**/api/account/board", route => route.fulfill({status:204}));
  await page.route("**/api/account/admin", route => {
    calls++;
    expect(route.request().headers()["e6paint-account-subject"]).toBe("ada");
    return route.fulfill({json:{
      observed_at: 1700000100, guests_reported:true,
      users:[{name:"Ada", subject:"ada", active:true},{name:"Lin", subject:"lin", active:false}],
      workspaces:[{kind:"guest", name:"Guest 1024", active:false},
        {kind:"room",name:"shared",owner:"<em>Owner</em>",connections:2,active:true}],
    }});
  });
  await page.goto("/me");
  await page.getByText("Administration", {exact:true}).click();
  const results = page.locator("#admin-results");
  await expect(results).toContainText("Guest 1024");
  await expect(results).toContainText("<em>Owner</em>");
  await page.getByLabel("Active only").check();
  await expect(results).not.toContainText("Guest 1024");
  await expect(results).not.toContainText("Lin");
  await expect(results).toContainText("2 connected");
  await page.getByRole("searchbox").fill("Ada");
  await expect(results).not.toContainText("shared");
  role = "developer";
  const before = calls;
  await page.evaluate(() => window.dispatchEvent(new Event("focus")));
  await expect(page.locator("#admin-view")).toBeHidden();
  await expect(results).toBeEmpty();
  expect(calls).toBe(before);
});
