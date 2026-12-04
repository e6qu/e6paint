const { test, expect } = require("@playwright/test");
const { collector, waitPainted } = require("./helpers");

test.use({ headless: false });

function waitForFrame(page) {
  return page.evaluate(
    () => new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve))),
  );
}

for (const deviceScaleFactor of [1, 2]) {
  test.describe(`selection at device scale ${deviceScaleFactor}`, () => {
    test.use({ deviceScaleFactor });

    test("resize handles track the object in CSS coordinates", async ({ page }) => {
      const lines = collector(page);
      await page.goto("/");
      await waitPainted(page, lines);
      const boardAnnouncement = page.locator("#e6-live-region");
      await expect(boardAnnouncement).toHaveText(/^[1-9]\d* elements? on the board/, {
        timeout: 45_000,
      });

      const canvas = page.locator("#e6paint_canvas");
      await page.mouse.click(250, 200);
      await page.keyboard.press("4");
      await page.mouse.move(300, 240);
      await expect(canvas).toHaveCSS("cursor", "crosshair");
      await page.mouse.down();
      await waitForFrame(page);
      await page.mouse.move(560, 420, { steps: 12 });
      await waitForFrame(page);
      await page.mouse.up();
      await expect(boardAnnouncement).toHaveText(/1 element selected$/);

      await page.mouse.move(558, 418);
      await expect(canvas).toHaveCSS("cursor", "nwse-resize");

      await page.mouse.move(560, 420);
      await page.mouse.down();
      await waitForFrame(page);
      await page.mouse.move(640, 480, { steps: 10 });
      await waitForFrame(page);
      await page.mouse.up();

      await page.mouse.move(560, 420);
      await expect(canvas).toHaveCSS("cursor", "default");
      await page.mouse.move(638, 478);
      await expect(canvas).toHaveCSS("cursor", "nwse-resize");
    });
  });
}
