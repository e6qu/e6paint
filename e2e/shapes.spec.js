const { test, expect } = require("@playwright/test");
const { collector, waitPainted, waitForFrame } = require("./helpers");

test.use({
  viewport: { width: 1360, height: 840 },
  launchOptions: { headless: false, args: ["--enable-unsafe-webgpu", "--force-device-scale-factor=1"] },
});

const send = (page, request) =>
  page.evaluate((cmd) => window.e6paint.command(cmd), request);
const read = (page) => send(page, { op: "read" });

test.beforeEach(async ({ page }) => {
  const log = collector(page);
  await page.goto("/?demo=1");
  await waitPainted(page, log);
  await send(page, { op: "panel", tab: null });
  await send(page, { op: "view", center: { x: 680, y: 420 }, zoom: 1 });
  await waitForFrame(page);
});

// Deliver both endpoints synchronously, with no animation frame for egui to
// recognize a drag. A fast pointer can also skip all intermediate moves.
async function quickDrag(page, x, y, endX, endY, modifiers = {}) {
  await page.mouse.move(x, y);
  await waitForFrame(page);
  await page.locator("#e6paint_canvas").evaluate((canvas, { x, y, endX, endY, modifiers }) => {
    for (const [type, clientX, clientY, buttons] of [["pointerdown", x, y, 1], ["pointerup", endX, endY, 0]]) {
      canvas.dispatchEvent(new PointerEvent(type, {
        pointerType: "mouse", pointerId: 1, isPrimary: true, button: 0, buttons, bubbles: true,
        clientX, clientY, ...modifiers,
      }));
    }
  }, { x, y, endX, endY, modifiers });
  await waitForFrame(page);
}

test("fast drawing uses the release position and tool keys leave the last label intact", async ({ page }) => {
  await page.mouse.click(37, 350);
  await expect.poll(async () => (await read(page)).tool).toBe("Rect");
  await quickDrag(page, 550, 400, 200, 215);
  const first = (await read(page)).elements[0];
  expect(first).toMatchObject({ kind: "Rect", bounds: { min: { x: 200, y: 215 }, max: { x: 550, y: 400 } } });
  await send(page, { op: "label", id: first.id, text: "Original" });
  await page.keyboard.press("o");
  await expect.poll(async () => (await read(page)).tool).toBe("Ellipse");
  await quickDrag(page, 800, 430, 900, 450, { shiftKey: true, altKey: true });
  const state = await read(page);
  expect(state.elements[0].text).toBe("Original");
  expect(state.elements[1]).toMatchObject({ kind: "Ellipse", bounds: { min: { x: 700, y: 330 }, max: { x: 900, y: 530 } } });
  await page.keyboard.press("Enter");
  await expect.poll(async () => (await read(page)).editing).toBe(state.elements[1].id);
  await page.keyboard.type("solar");
  await page.keyboard.press("Enter");
  await expect.poll(async () => (await read(page)).elements[1].text).toBe("solar");
});

test("ribbon and rail drags place one object, including a fast drop", async ({ page }) => {
  await quickDrag(page, 37, 350, 240, 225);
  expect((await read(page)).elements).toMatchObject([{ kind: "Rect", bounds: { min: { x: 240, y: 225 } } }]);
  await page.mouse.click(37, 350);
  await expect.poll(async () => (await read(page)).tool).toBe("Rect");
  await quickDrag(page, 484, 91, 660, 390);
  const result = await read(page);
  expect(result.elements).toHaveLength(2);
  expect(result.elements[1]).toMatchObject({ diagram: { form: "Diamond" }, bounds: { min: { x: 660, y: 390 } } });
});

test("repeat drawing respects cancellation, one-step undo and the zoomed viewport", async ({ page }) => {
  await send(page, { op: "settings", repeat: true });
  await send(page, { op: "view", center: { x: 5000, y: -1000 }, zoom: 2 });
  await page.keyboard.press("s");
  await expect.poll(async () => (await read(page)).tool).toBe("Rect");
  await quickDrag(page, 680, 420, 940, 560);
  await page.mouse.click(300, 250);
  const state = await read(page);
  expect(state.elements).toHaveLength(2);
  expect(state.elements[0].bounds).toEqual({ min: { x: 5000, y: -1000 }, max: { x: 5130, y: -930 } });
  expect(state.tool).toBe("Rect");
  await page.mouse.move(260, 380);
  await page.mouse.down();
  await page.mouse.move(800, 500, { steps: 5 });
  await page.keyboard.press("Escape");
  await waitForFrame(page);
  await page.mouse.up();
  expect((await read(page)).elements).toEqual(state.elements);
  await send(page, { op: "toolbar", command: "Undo" });
  expect((await read(page)).elements).toEqual([state.elements[0]]);
});

test("restore the outline when saved styles would make a shape invisible", async ({ page }) => {
  await send(page, {
    op: "settings",
    defaults: { borderless: true, fill: 0, pen: { width: 7, color: 0xff1a1a2e } },
  });
  await page.keyboard.press("s");
  await expect.poll(async () => (await read(page)).tool).toBe("Rect");
  await page.mouse.click(310, 320);
  expect((await read(page)).elements).toHaveLength(0);
  await page.mouse.click(908, 92);
  await waitForFrame(page);
  await page.mouse.click(955, 165);
  await expect.poll(async () => (await read(page)).settings.defaults.borderless).toBe(false);
  await quickDrag(page, 250, 180, 520, 430);
  const state = await read(page);
  expect(state.elements).toHaveLength(1);
  expect(state.elements[0].stroke.width).toBe(7);
});
