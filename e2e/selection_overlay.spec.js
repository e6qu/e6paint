const { test, expect } = require("@playwright/test");
const { collector, waitPainted } = require("./helpers");

async function containsSelectionBlue(page, x, y) {
  const screenshot = await page.screenshot({
    clip: { x: x - 3, y: y - 3, width: 7, height: 7 },
  });
  return page.evaluate(async (png) => {
    const response = await fetch(`data:image/png;base64,${png}`);
    const image = await createImageBitmap(await response.blob());
    const canvas = new OffscreenCanvas(image.width, image.height);
    const ctx = canvas.getContext("2d");
    ctx.drawImage(image, 0, 0);
    const { data } = ctx.getImageData(0, 0, image.width, image.height);
    for (let i = 0; i < data.length; i += 4) {
      if (data[i] < 85 && data[i + 1] > 100 && data[i + 2] > 200) return true;
    }
    return false;
  }, screenshot.toString("base64"));
}

for (const deviceScaleFactor of [1, 2]) {
  test.describe(`selection at device scale ${deviceScaleFactor}`, () => {
    test.use({ deviceScaleFactor, headless: false });

    test("outline stays on the object while hovering and resizing its handle", async ({ page }) => {
      const lines = collector(page);
      await page.goto("/");
      await waitPainted(page, lines);
      await expect(page.locator("#e6-live-region")).toHaveText(/^[1-9]\d* elements? on the board/);

      const canvas = page.locator("#e6paint_canvas");
      await page.mouse.click(250, 200);
      await page.keyboard.press("4");
      await page.mouse.move(300, 240);
      await expect(canvas).toHaveCSS("cursor", "crosshair");
      await page.mouse.down();
      await page.mouse.move(560, 420, { steps: 12 });
      await page.mouse.up();
      await expect.poll(() => containsSelectionBlue(page, 400, 240)).toBe(true);

      await page.mouse.move(558, 418);
      await expect(canvas).toHaveCSS("cursor", "nwse-resize");
      await expect.poll(() => containsSelectionBlue(page, 400, 240)).toBe(true);

      await page.mouse.move(560, 420);
      await page.mouse.down();
      await page.mouse.move(640, 480, { steps: 10 });
      await page.mouse.up();
      await expect.poll(() => containsSelectionBlue(page, 640, 450)).toBe(true);
    });
  });
}
