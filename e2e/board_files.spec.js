const { expect, test } = require("@playwright/test");
const { readFile } = require("node:fs/promises");
const { collector, waitForFrame, waitPainted } = require("./helpers");

const command = (page, request) =>
  page.evaluate(body => window.e6paint.command(body), request);

test("upload a large image and round-trip an editable board file", async ({ page }) => {
  const messages = collector(page);
  await page.goto("/");
  await waitPainted(page, messages);
  await expect.poll(() => page.locator("#e6paint_canvas").evaluate(canvas =>
    canvas.width === Math.round(canvas.getBoundingClientRect().width * devicePixelRatio)
  )).toBe(true);
  await command(page, { op: "reset_local", confirm: true });
  await command(page, { op: "rename", title: "Files" });
  await waitForFrame(page);
  const read = () => command(page, { op: "read" });
  const compact = page.viewportSize().width < 740;
  const menuX = compact ? 81 : 202;
  const click = test.info().project.use.hasTouch
    ? (x, y) => page.touchscreen.tap(x, y)
    : async (x, y) => {
      await page.mouse.move(x, y);
      await waitForFrame(page);
      await page.mouse.down();
      await waitForFrame(page);
      await page.mouse.up();
      await waitForFrame(page);
    };
  const pickAction = async y => {
    await click(menuX, 36);
    await waitForFrame(page);
    await click(menuX + 30, y);
  };

  const source = await page.evaluate(() => {
    const canvas = document.createElement("canvas");
    canvas.width = 3000;
    canvas.height = 1500;
    const ctx = canvas.getContext("2d");
    ctx.fillStyle = "rgba(57, 110, 211, 0.6)";
    ctx.fillRect(0, 0, canvas.width, canvas.height);
    return canvas.toDataURL("image/png").split(",")[1];
  });
  const imageChooser = page.waitForEvent("filechooser", { timeout: 5000 });
  await pickAction(140);
  await (await imageChooser).setFiles({
    name: "large.png",
    mimeType: "image/png",
    buffer: Buffer.from(source, "base64"),
  });
  await expect.poll(async () => (await read()).elements.map(element => element.kind))
    .toEqual(["Image"]);

  const storedPng = async () => {
    const { svg } = await command(page, { op: "export", format: "svg" });
    const encoded = svg.match(new RegExp('data:image/png;base64,([^"]+)'))?.[1];
    expect(encoded).toBeTruthy();
    return Buffer.from(encoded, "base64");
  };
  const resized = await storedPng();
  expect([resized.readUInt32BE(16), resized.readUInt32BE(20)]).toEqual([2048, 1024]);
  expect(resized[25]).toBe(6); // PNG truecolor with alpha.

  const downloading = page.waitForEvent("download", { timeout: 5000 });
  await pickAction(70);
  const download = await downloading;
  expect(download.suggestedFilename()).toBe("Files.e6p");
  const saved = await readFile(await download.path());
  await command(page, {
    op: "create", kind: "Rect", bounds: { min: { x: 0, y: 0 }, max: { x: 60, y: 40 } },
  });
  await expect.poll(async () => (await read()).elements.length).toBe(2);
  const autosavedSize = () => page.evaluate(async () => {
    const root = await navigator.storage.getDirectory();
    return (await (await root.getFileHandle("board.e6p")).getFile()).size;
  });
  await expect.poll(autosavedSize).toBeGreaterThan(saved.length);
  const changedSize = await autosavedSize();

  const rejected = page.waitForEvent("console", {
    predicate: message => message.text().includes("Could not open this board file"),
  });
  await page.setInputFiles("#e6_board_input", {
    name: "invalid.e6p", mimeType: "application/octet-stream", buffer: Buffer.from("invalid"),
  });
  await rejected;
  expect((await read()).elements.length).toBe(2);

  await pickAction(103);
  await waitForFrame(page);
  const boardChooser = page.waitForEvent("filechooser", { timeout: 5000 });
  const { width, height } = page.viewportSize();
  await click(width / 2 - 60, height / 2 + 38);
  await (await boardChooser).setFiles({
    name: download.suggestedFilename(), mimeType: "application/octet-stream", buffer: saved,
  });
  await expect.poll(async () => (await read()).elements.map(element => element.kind))
    .toEqual(["Image"]);
  expect((await read()).title).toBe("Files");
  expect(await storedPng()).toEqual(resized);
  await expect.poll(autosavedSize).toBeLessThan(changedSize);
  await page.reload();
  await expect.poll(async () => {
    if (!await page.evaluate(() => !!window.e6paint)) return null;
    return await read().catch(() => null);
  }).toMatchObject({ title: "Files", elements: [{ kind: "Image" }] });
});
