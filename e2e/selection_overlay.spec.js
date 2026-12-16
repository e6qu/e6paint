const { test: base, expect } = require("@playwright/test");
const { collector, waitPainted, waitForFrame } = require("./helpers");

for (const deviceScaleFactor of [1, 2]) {
  const test = base.extend({
    browser: async ({ playwright, launchOptions }, use) => {
      // Eframe sizes the backing surface from ResizeObserver's device pixels,
      // so browser context emulation alone leaves that surface at native scale.
      const browser = await playwright.chromium.launch({
        ...launchOptions,
        headless: false,
        args: [...(launchOptions.args ?? []), `--force-device-scale-factor=${deviceScaleFactor}`],
      });
      try {
        await use(browser);
      } finally {
        await browser.close();
      }
    },
  });
  test.describe(`selection at device scale ${deviceScaleFactor}`, () => {
    test.use({ deviceScaleFactor });

    test("script text renders as distinct glyphs at rest and during playback", async ({ page }) => {
      await page.setViewportSize({ width: 1360, height: 840 });
      const lines = collector(page);
      await page.goto("/#demo/lesson/2");
      await waitPainted(page, lines);
      const lesson = action => page.evaluate(action => window.e6paint.command({ op: "tutorial", action }), action);
      await lesson({ kind: "frame", fill: 0xff252653 });
      await lesson({ kind: "draw", shape: "ellipse", fill: 0xffffbd44, x: 360, y: 180, width: 190, height: 190 });
      const source = "frame 1\ncamera\nat 0 1 0 0 0\nat 3000 2 0 0 0";
      await lesson({ kind: "run", source });
      for (const kind of ["pause", "play"]) {
        await lesson({ kind });
        await waitForFrame(page);
        // The script can still execute when glyphs sample the wrong part of the
        // font texture. Inspect the mint keywords in the rendered editor.
        const bands = await page.evaluate(async scale => {
          const { base64 } = await window.e6paint.command({ op: "screenshot", scope: "editor" });
          const bytes = Uint8Array.from(atob(base64), c => c.charCodeAt(0));
          const image = await createImageBitmap(new Blob([bytes], { type: "image/png" }));
          // The example above the editor varies in height with the lesson.
          const width = 90 * scale, height = 500 * scale;
          const ctx = new OffscreenCanvas(width, height).getContext("2d");
          ctx.drawImage(image, -900 * scale, -250 * scale);
          image.close();
          const pixels = ctx.getImageData(0, 0, width, height).data;
          const rows = [];
          let line;
          for (let y = 0; y < height; y++) {
            let count = 0;
            for (let x = 0; x < width; x++) {
              const i = 4 * (y * width + x);
              if (pixels[i + 1] > 128 && pixels[i + 1] - pixels[i] > 30 && pixels[i + 2] > 120) {
                if (!line) {
                  line = { left: x, right: x, height: 0, ink: 0 };
                  rows.push(line);
                }
                line.left = Math.min(line.left, x);
                line.right = Math.max(line.right, x);
                count++;
              }
            }
            if (count) {
              line.ink += count;
              line.height++;
            } else line = undefined;
          }
          return rows.map(r => r.ink / ((r.right - r.left + 1) * r.height));
        }, deviceScaleFactor);
        expect(bands).toHaveLength(2);
        // Solid rectangles have very little background between strokes.
        for (const coverage of bands) {
          expect(coverage).toBeGreaterThan(0.10);
          expect(coverage).toBeLessThan(0.55);
        }
      }
    });

    test("resize handles track the object in CSS coordinates", async ({ page }) => {
      const lines = collector(page);
      await page.goto("/");
      await waitPainted(page, lines);
      const boardAnnouncement = page.locator("#e6-live-region");
      await expect(boardAnnouncement).toHaveText(/^[1-9]\d* elements? on the board/, {
        timeout: 45_000,
      });

      const canvas = page.locator("#e6paint_canvas");
      await expect.poll(() => canvas.evaluate((el) => el.width / el.clientWidth)).toBe(
        deviceScaleFactor,
      );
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
