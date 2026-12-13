const { test, expect } = require("@playwright/test");
const { collector, waitPainted } = require("./helpers");

test.use({
  viewport: { width: 1360, height: 840 },
  launchOptions: {
    headless: false,
    args: ["--enable-unsafe-webgpu", "--force-device-scale-factor=1"],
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
    await page.mouse.move(x, y);
    await expect(canvas).toHaveCSS("cursor", cursor);
  };
  await page.mouse.click(760, 92);
  await page.keyboard.press("4");
  await move(520, 200, "crosshair");
  await page.mouse.down();
  await page.mouse.move(680, 420, { steps: 12 });
  await page.mouse.up();
  await expect(announcement).toHaveText(/1 element selected$/);
  await move(678, 418, "nwse-resize");

  // Zoom around the centre handle, then pan away from all content.
  await page.mouse.click(1242, 806);
  await move(678, 418, "nwse-resize");
  await page.keyboard.down("Space");
  await move(700, 420, "grab");
  await page.mouse.down();
  await page.mouse.move(900, 520, { steps: 10 });
  await page.mouse.up();
  await page.keyboard.up("Space");
  await move(878, 518, "nwse-resize");
  await page.mouse.click(1234, 36);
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
  await page.mouse.click(1278, 804);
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
  const share = async (itemY) => {
    await page.mouse.move(1307, 37);
    await expect(page.locator("#e6paint_canvas")).toHaveCSS("cursor", "pointer");
    await page.mouse.click(1307, 37);
    // egui measures the popup in one frame and places its controls on the next.
    await page.evaluate(() => new Promise(resolve =>
      requestAnimationFrame(() => requestAnimationFrame(() => requestAnimationFrame(resolve)))
    ));
    await page.mouse.click(1210, itemY);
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

  const guest = await context.newPage();
  const guestLines = collector(guest);
  await guest.goto(view.href);
  await waitPainted(guest, guestLines);
  await expect(guest.locator("#e6-live-region")).toHaveText(
    `${count} elements on the board, nothing selected`
  );
  await expect.poll(() => guestLines.some(line => line.includes("view-only session"))).toBe(true);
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
