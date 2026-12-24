// Shared e2e helpers.

const os = require("os");
const { expect } = require("@playwright/test");

/// The platform modifier key (cmd on macOS, ctrl elsewhere).
const modKey = os.platform() === "darwin" ? "Meta" : "Control";

/**
 * Wait until the app announces its first painted frame ("first frame painted"
 * at info level). Debug-wasm boots can take tens of seconds; fixed sleeps are
 * worthless against that.
 */
async function waitPainted(page, collector) {
  await expect
    .poll(() => collector.some((t) => t.includes("first frame painted")), {
      timeout: 60_000,
      intervals: [250, 500, 1_000, 2_000],
    })
    .toBe(true);
}

// A frame can render while the local save or initial room snapshot is loading.
async function waitBoardReady(page, ready = Boolean) {
  await expect.poll(async () => {
    const board = await page.evaluate(async () => {
      try {
        return await window.e6paint.command({ op: "read" });
      } catch (error) {
        if (error.message === "Board is loading") return null;
        throw error;
      }
    });
    return ready(board);
  }, { timeout: 30_000 }).toBe(true);
}

/** Per-page console collector (info + error lines). */
function collector(page) {
  const lines = [];
  page.on("console", (msg) => {
    if (msg.type() === "info" || msg.type() === "warn" || msg.type() === "error")
      lines.push(msg.text());
  });
  return lines;
}

function waitForFrame(page) {
  return page.evaluate(
    () => new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve))),
  );
}

async function pixel(page, x, y) {
  const sample = await page.screenshot();
  return page.evaluate(async ({ base64, x, y }) => {
    const bitmap = await createImageBitmap(await (await fetch("data:image/png;base64," + base64)).blob());
    const ctx = new OffscreenCanvas(1, 1).getContext("2d");
    ctx.drawImage(bitmap, x, y, 1, 1, 0, 0, 1, 1);
    bitmap.close();
    return [...ctx.getImageData(0, 0, 1, 1).data];
  }, { base64: sample.toString("base64"), x, y });
}

module.exports = { pixel, waitPainted, waitBoardReady, collector, waitForFrame, modKey };
