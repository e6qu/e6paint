const { test, expect } = require("@playwright/test");
const { collector, waitPainted, waitForFrame, modKey } = require("./helpers");

test.use({
  viewport: { width: 1360, height: 840 },
  launchOptions: {
    headless: false,
    args: ["--enable-unsafe-webgpu", "--force-device-scale-factor=1"],
  },
});

async function open(page, url = "/?demo=1") {
  const log = collector(page);
  await page.goto(url);
  await waitPainted(page, log);
  await waitForFrame(page);
}
const send = (page, request) => page.evaluate(cmd => window.e6paint.command(cmd), request);
const read = page => send(page, { op: "read" });
const toolbar = (page, command) => send(page, { op: "toolbar", command });
const seek = (page, time_ms) => toolbar(page, { Animation: { time_ms, playing: false } });

async function click(page, x, y) {
  await page.mouse.move(x, y, { steps: 4 });
  await waitForFrame(page);
  await page.mouse.click(x, y, { delay: 90 });
  await waitForFrame(page);
}

test("edit the sun on the stage, then save an expression without expanding it", async ({ page }) => {
  await open(page);
  await send(page, { op: "settings", reduced_motion: true });
  const { frames } = await send(page, { op: "insert_template", template: "Cutscene" });
  const source = async () => (await read(page)).elements.find(e => e.id === frames[0]).script;
  const original = await source();
  await waitForFrame(page);
  await click(page, 941, 92);
  await waitForFrame(page);
  await click(page, 958, 590); // Sun at 3.8 s
  await click(page, 539, 314);
  await click(page, 1101, 666);
  await expect.poll(source).not.toBe(original);
  const moved = await source();
  const track = moved.split("object ")[1];
  expect(Math.abs(Number(track.match(/at 3800 1 0 (\S+)/)[1]))).toBeGreaterThan(0.1);
  await click(page, 941, 92);
  await waitForFrame(page);
  await click(page, 402, 175); // Code
  await click(page, 319, 350);
  await page.keyboard.press(modKey + "+a");
  const script = [
    "frame " + frames[0],
    "loop pingpong",
    "camera",
    "at 0 1 0 0 0",
    "let beat 600",
    "repeat 4",
    " after beat 1+i*0.1 (i+1)*45 0 0 linear",
    "end",
  ].join("\n");
  await page.keyboard.type(script);
  await waitForFrame(page);
  await click(page, 1101, 666);
  await expect.poll(source).toBe(script);
  await toolbar(page, "Present");
  await seek(page, 1200);
  expect((await read(page)).presentation.rotation).toBeCloseTo(90, 2);
  await toolbar(page, "ExitPresentation");
  await toolbar(page, "Undo");
  expect(await source()).toBe(moved);
});

test("paired scenes hand off on time and a shared paused moment restores on a fresh page", async ({ page, browser }) => {
  await open(page);
  await send(page, { op: "insert_template", template: "LinkedAnimation", present: true });
  const initial = await read(page);
  expect(initial.presentation.animation.playing).toBe(true);
  await expect.poll(async () => (await read(page)).presentation.index, { timeout: 9000 }).toBe(1);
  await seek(page, 1200);
  await expect.poll(() => new URL(page.url()).hash).toBe("#demo/linked-animation/iris/slide/2/time/1200");
  const guest = await browser.newPage();
  try {
    await open(guest, page.url());
    const slide = (await read(guest)).presentation;
    expect(slide.index).toBe(1);
    expect(slide.animation).toMatchObject({ time_ms: 1200, playing: false });
  } finally { await guest.close(); }
  await seek(page, 0);
  await send(page, { op: "navigate", direction: "previous" });
  const back = (await read(page)).presentation;
  expect(back.index).toBe(0);
  expect(back.animation).toMatchObject({ time_ms: 2700, playing: false });
  await toolbar(page, "ExitPresentation");
  expect((await read(page)).elements).toEqual(initial.elements);
});
