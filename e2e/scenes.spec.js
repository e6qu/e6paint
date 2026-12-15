const { test, expect } = require("@playwright/test");
const { collector, waitPainted, waitForFrame } = require("./helpers");

test.use({
  viewport: { width: 1360, height: 840 },
  launchOptions: {
    headless: false,
    args: ["--enable-unsafe-webgpu", "--force-device-scale-factor=1"],
  },
});

const send = (page, request) => page.evaluate(cmd => window.e6paint.command(cmd), request);
const read = page => send(page, { op: "read" });
const scenes = page => send(page, { op: "scenes" });
async function open(page, url = "/?demo=1") {
  const log = collector(page);
  await page.goto(url);
  await waitPainted(page, log);
  await send(page, { op: "settings", reduced_motion: true });
  await waitForFrame(page);
}

async function click(page, x, y) {
  await page.mouse.move(x, y, { steps: 4 });
  await waitForFrame(page);
  await page.mouse.click(x, y, { delay: 75 });
  await waitForFrame(page);
}

test("find and play a trigger, return to its list and open the scene gallery", async ({ page }) => {
  await open(page);
  const { frames } = await send(page, { op: "insert_template", template: "OceanExplorer" });
  await click(page, 1094, 36);
  await expect.poll(async () => (await read(page)).panel).toBe("Scenes");
  const inventory = await scenes(page);
  expect(inventory).toMatchObject({ scenes: 3, triggers: 4, scripts: 0, issues: 0 });
  const returns = inventory.entries.filter(e => e.name === "Surface");
  expect(returns.map(e => e.source_frame)).toEqual(frames.slice(1));
  await click(page, 1110, 286);
  expect((await read(page)).selection).toEqual([inventory.entries[1].id]);
  await click(page, 1319, 287);
  await expect.poll(async () => (await read(page)).presentation.index).toBe(1);
  await page.keyboard.press("Escape");
  await expect.poll(async () => (await read(page)).presentation.index).toBeNull();
  expect((await read(page)).panel).toBe("Scenes");
  expect(await scenes(page)).toEqual(inventory);
  await click(page, 1285, 97);
  await expect(page).toHaveURL(/#demo\/gallery\/scenes\/iris/);
  await page.reload();
  await expect.poll(async () => page.evaluate(() => window.e6paint?.command !== undefined)).toBe(true);
  await expect.poll(async () => (await read(page)).panel).toBe("Library");
  await waitForFrame(page);
  await click(page, 654, 325);
  await expect.poll(async () => (await read(page)).presentation.index).toBe(0);
  expect((await scenes(page)).scripts).toBe(3);
  await expect.poll(async () => (await read(page)).view.transitioning).toBe(false);
  await page.mouse.move(283, 586);
  await expect(page.locator("#e6paint_canvas")).toHaveCSS("cursor", "pointer");
  await click(page, 283, 586);
  await expect.poll(async () => (await read(page)).presentation.animation?.duration_ms).toBe(1550);
});

test("filter scripts across decks and edit one directly from the page list", async ({ page }) => {
  await open(page);
  for (const template of ["Storyboard", "StageCues", "LaunchSequence"]) {
    await send(page, { op: "insert_template", template });
  }
  await click(page, 1094, 36);
  await click(page, 1280, 139);
  const inventory = await scenes(page);
  expect(inventory).toMatchObject({ scenes: 7, triggers: 9, scripts: 6, issues: 0 });
  await click(page, 1319, 234);
  await expect.poll(async () => (await read(page)).presentation.animation?.duration_ms).toBe(1550);
  await page.keyboard.press("Escape");
  await expect.poll(async () => (await read(page)).presentation.index).toBeNull();
  await click(page, 1285, 234);
  await click(page, 630, 588);
  await click(page, 558, 332);
  await click(page, 1100, 634);
  expect((await scenes(page)).entries.find(e => e.name === "Spin").keys).toBe(4);
  await click(page, 1100, 183);
  await page.keyboard.type("Bounce");
  await page.keyboard.press("Enter");
  const bounce = inventory.entries.find(e => e.name === "Bounce");
  await expect.poll(async () => (await read(page)).selection).toEqual([bounce.id]);
  expect((await read(page)).panel).toBe("Scenes");
  await page.setViewportSize({ width: 390, height: 770 });
  await waitForFrame(page);
  await expect.poll(async () => (await read(page)).view.viewport.width).toBe(390);
  await page.mouse.move(349, 234);
  await expect(page.locator("#e6paint_canvas")).toHaveCSS("cursor", "pointer");
  await click(page, 349, 234);
  await expect.poll(async () => (await read(page)).presentation.animation?.duration_ms).toBe(1300);
});

test("turn an existing object into a button and undo without closing the list", async ({ page }) => {
  await open(page);
  const { frames } = await send(page, { op: "insert_template", template: "StageCues" });
  const title = (await read(page)).elements.find(e => e.text === "Shape theatre");
  await send(page, { op: "select", ids: [title.id] });
  await click(page, 1094, 36);
  await click(page, 1250, 97);
  await click(page, 1022, 664);
  await expect.poll(async () => (await scenes(page)).triggers).toBe(4);
  const entry = (await scenes(page)).entries.find(e => e.id === title.id);
  expect(entry.targets).toEqual(frames);
  await send(page, { op: "toolbar", command: "Undo" });
  expect((await scenes(page)).triggers).toBe(3);
  expect((await read(page)).panel).toBe("Scenes");
});
