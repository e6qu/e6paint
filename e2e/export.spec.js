// Export e2e: cmd/ctrl+E (SVG) and cmd/ctrl+shift+E (PNG) download real files
// from the live wasm app — including the resvg text-rasterization path on wasm,
// which has no system fonts to lean on.
//
// Two separate tests: Chromium throttles multiple automatic downloads in one
// context, so each export gets a fresh page.

const fs = require("fs");
const os = require("os");
const base = require("@playwright/test");
const { expect } = require("@playwright/test");
const { waitPainted, waitBoardReady, collector } = require("./helpers");

const isMac = os.platform() === "darwin";
const modKey = isMac ? "Meta" : "Control";

// Chromium throttles automatic downloads per browser process (a couple per
// time window). Each export test gets a fresh browser so the budget resets.
const test = base.test.extend({
  browser: async ({ playwright }, use) => {
    const instance = await playwright.chromium.launch({
      args: process.env.E6PAINT_RELEASE_E2E === "1"
        ? ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"]
        : [],
    });
    await use(instance);
    await instance.close();
  },
});

async function seedBoard(page, url) {
  const lines = collector(page);
  await page.goto(url);
  await waitPainted(page, lines);
  await waitBoardReady(page);

  // Give the board content: a rect and a text element (text exercises resvg's
  // font path on wasm).
  await page.keyboard.press("4");
  const canvas = page.locator("#e6paint_canvas");
  const box = await canvas.boundingBox();
  const cx = box.x + box.width / 2;
  const cy = box.y + box.height / 2;
  await page.mouse.move(cx - 120, cy - 80);
  await page.mouse.down();
  await page.mouse.move(cx + 40, cy + 40, { steps: 8 });
  await page.mouse.up();
  await page.keyboard.press("7");
  await page.mouse.click(cx + 120, cy - 40);
  await page.waitForTimeout(700);
  // Slow typing: each key lands in its own frame, so every set_text applies.
  await page.keyboard.type("export me", { delay: 60 });
  await page.keyboard.press("Escape");
  await page.waitForTimeout(800);
  return lines;
}

// Room-first empty sessions: the demo board's 2,500 elements would make the
// synchronous wasm PNG raster freeze the page for ~30 s (the parked §14 worker
// offload). Two elements isolate the export path itself.
test("cmd/ctrl+E downloads valid SVG", async ({ page, request }) => {
  const room = await (await request.post("http://127.0.0.1:8480/rooms")).json();
  const lines = await seedBoard(
    page,
    `/?room=${room.room_id}&token=${room.token}`
  );

  // The inline editor's keystroke sync lands over consecutive frames; retry the
  // export until the downloaded SVG reflects the typed text.
  let svgText = String();
  for (let attempt = 0; attempt < 5; attempt++) {
    const download = page.waitForEvent("download", { timeout: 15_000 });
    await page.keyboard.press(`${modKey}+e`);
    const file = await download;
    expect(file.suggestedFilename()).toMatch(/\.svg$/);
    svgText = fs.readFileSync(await file.path(), "utf8");
    if (svgText.includes("export me")) break;
    await page.waitForTimeout(1_500);
  }
  expect(svgText.startsWith("<svg")).toBe(true);
  expect(svgText).toContain("export me");

  const problems = lines.filter(
    (t) => t.includes("failed") || t.includes("panicked") || t.startsWith("error:")
  );
  expect(problems, `console problems: ${problems.join(" | ")}`).toEqual([]);
});

test.setTimeout(180_000);
test("cmd/ctrl+shift+E downloads valid PNG", async ({ page, request }) => {
  const room = await (await request.post("http://127.0.0.1:8480/rooms")).json();
  const lines = await seedBoard(
    page,
    `/?room=${room.room_id}&token=${room.token}`
  );

  // The raster worker initializes (3.9 MB wasm) and rasterizes off-thread;
  // under suite load that can take a while past the first attempt.
  const download = page.waitForEvent("download", { timeout: 60_000 });
  await page.keyboard.press(`${modKey}+Shift+e`);
  const file = await download.catch(async (err) => {
    console.log("PNG EXPORT TIMEOUT; app console:\n" + lines.join("\n"));
    throw err;
  });
  expect(file.suggestedFilename()).toMatch(/\.png$/);
  const bytes = fs.readFileSync(await file.path());
  expect(
    bytes
      .subarray(0, 8)
      .equals(Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]))
  ).toBe(true);
  expect(bytes.length).toBeGreaterThan(1_000);

  const problems = lines.filter(
    (t) => t.includes("failed") || t.includes("panicked") || t.startsWith("error:")
  );
  expect(problems, `console problems: ${problems.join(" | ")}`).toEqual([]);
});

test("reopens exported JSON through the board file input", async ({ page }) => {
  const lines = collector(page);
  await page.goto("/");
  await waitPainted(page, lines);
  await waitBoardReady(page);
  const send = (data) => page.evaluate((command) => window.e6paint.command(command), data);
  await send({ op: "reset_local", confirm: true });
  await send({ op: "rename", title: "Portable JSON board" });
  const shape = await send({
    op: "create", kind: "Rect", name: "portable_shape",
    bounds: { min: { x: 10, y: 20 }, max: { x: 110, y: 80 } },
  });
  const json = await send({ op: "export", format: "json" });
  await send({ op: "reset_local", confirm: true });
  await page.locator("#e6_board_input").setInputFiles({
    name: "portable.json", mimeType: "application/json", buffer: Buffer.from(JSON.stringify(json)),
  });
  await expect.poll(async () => (await send({ op: "read" })).title).toBe("Portable JSON board");
  expect((await send({ op: "read" })).elements[0].id).toBe(shape.id);
});

test("exports scoped artwork and ordered slides in the browser", async ({ page, request }) => {
  const room = await (await request.post("http://127.0.0.1:8480/rooms")).json();
  const lines = collector(page);
  await page.goto(`/?room=${room.room_id}&token=${room.token}`);
  await waitPainted(page, lines);
  await waitBoardReady(page);
  const send = (command) => page.evaluate((cmd) => window.e6paint.command(cmd), command);
  const bounds = (x) => ({ min: { x, y: 80 }, max: { x: x + 120, y: 160 } });
  const { slide } = await send({ op: "deck", action: {
    kind: "create", name: "Review", origin: { x: 0, y: 0 },
  } });
  await send({ op: "deck", action: {
    kind: "add", slide, placement: "right", origin: { x: 1600, y: 0 },
  } });
  const artwork = await send({ op: "create", kind: "Rect", bounds: bounds(80), text: "First slide" });
  await send({ op: "create", kind: "Rect", bounds: bounds(1680), text: "Second slide" });
  await send({ op: "select", ids: [artwork.id] });
  const exportAs = (format, scope) => send({ op: "export", format, scope });
  const selection = { kind: "selection" };
  const scene = { kind: "scene", id: slide };
  const presentation = { kind: "presentation", slide };
  const { svg } = await exportAs("svg", selection);
  expect(svg).toContain("First slide");
  expect(svg).not.toContain("Second slide");
  const { html } = await exportAs("html", scene);
  expect(html).toMatch(/^<!doctype html>.*<svg/);
  expect(html).toContain("First slide");
  expect(html).not.toContain("Second slide");
  await send({ op: "set_script", id: slide,
    source: `frame ${slide}\ncamera\nat ms=0\nat ms=500 scale=2` });
  const result = await exportAs({ gif: { width: 160, start_ms: 50, duration_ms: 300,
    interval_ms: 100, repeat: true } }, scene);
  expect(result.mimeType).toBe("image/gif");
  const gif = Buffer.from(result.base64, "base64");
  expect(gif.toString("ascii", 0, 6)).toBe("GIF89a");
  expect(gif.readUInt16LE(6)).toBe(160);
  expect(gif.at(-1)).toBe(0x3b);
  const png = Buffer.from((await exportAs("png", selection)).base64, "base64");
  expect(png.toString("hex", 0, 8)).toBe("89504e470d0a1a0a");
  const pdf = Buffer.from((await exportAs("pdf", presentation)).base64, "base64");
  expect(pdf.toString("latin1")).toMatch(/^%PDF-[\s\S]*\/Count 2\b/);
  const zip = Buffer.from((await exportAs("png_zip", presentation)).base64, "base64");
  expect(zip.toString("hex", 0, 4)).toBe("504b0304");
  expect(zip.toString("latin1")).toMatch(/slide-001\.png[\s\S]*slide-002\.png/);
});
