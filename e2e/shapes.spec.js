const { test, expect } = require("@playwright/test");
const { collector, waitPainted, waitForFrame, pixel } = require("./helpers");

test.use({
  viewport: { width: 1360, height: 840 },
  launchOptions: { headless: false, args: ["--force-device-scale-factor=1"] },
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

// egui times clicks on release. Let it see the first click for a frame
// without adding CDP round trips and fixed sleeps to every press and release.
async function doubleClickCanvas(page, x, y) {
  await page.mouse.click(x, y);
  await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => resolve())));
  await page.mouse.click(x, y);
}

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
  await quickDrag(page, 432, 91, 660, 390);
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
  await page.mouse.click(961, 92);
  await waitForFrame(page);
  await page.mouse.click(1000, 180);
  await expect.poll(async () => (await read(page)).settings.defaults.borderless).toBe(false);
  await quickDrag(page, 250, 180, 520, 430);
  const state = await read(page);
  expect(state.elements).toHaveLength(1);
  expect(state.elements[0].stroke.width).toBe(7);
});

test("move, resize and connect in quick succession without picking another tool", async ({ page }) => {
  await page.keyboard.press("s");
  await quickDrag(page, 300, 220, 500, 340);
  await quickDrag(page, 400, 280, 610, 390);
  expect((await read(page)).elements[0].bounds.min).toEqual({ x: 510, y: 330 });
  await quickDrag(page, 710, 450, 740, 490);
  expect((await read(page)).elements[0].bounds.max).toEqual({ x: 740, y: 490 });
  await page.keyboard.press("o");
  await quickDrag(page, 900, 330, 1100, 490);
  await quickDrag(page, 881, 410, 740, 410);
  const { elements } = await read(page);
  expect(elements).toHaveLength(3);
  expect(elements[2].diagram.anchors.map(a => a.id)).toEqual([elements[1].id, elements[0].id]);
});

test("exit repeat mode, size a blank note and edit on double-click", async ({ page }) => {
  await page.keyboard.press("s");
  await waitForFrame(page);
  await page.mouse.move(996, 90);
  await expect(page.locator("#e6paint_canvas")).toHaveCSS("cursor", "pointer");
  await page.mouse.click(996, 90);
  await expect.poll(async () => (await read(page)).settings.repeat).toBe(true);
  await page.keyboard.press("Escape");
  await expect.poll(async () => (await read(page)).settings.repeat).toBe(false);
  await page.keyboard.press("s");
  await page.mouse.click(300, 310);
  await expect.poll(async () => (await read(page)).tool).toBe("Select");
  await page.keyboard.press("n");
  await quickDrag(page, 780, 500, 520, 300);
  const note = (await read(page)).elements[1];
  expect(note.bounds).toEqual({ min: { x: 520, y: 300 }, max: { x: 780, y: 500 } });
  expect(note.text).toBe("");
  expect(await read(page)).toMatchObject({ editing: null, tool: "Select", selection: [note.id] });
  await doubleClickCanvas(page, 640, 380);
  await expect.poll(async () => (await read(page)).editing).toBe(note.id);
  await page.keyboard.type("Ship it");
  await page.keyboard.press("Enter");
  await expect.poll(async () => (await read(page)).elements[1].text).toBe("Ship it");
  await page.mouse.click(37, 350);
  await expect.poll(async () => (await read(page)).tool).toBe("Rect");
  await page.mouse.click(37, 350);
  await expect.poll(async () => (await read(page)).tool).toBe("Select");
});

test("place multiple blank notes without dismissing a text editor", async ({ page }) => {
  await doubleClickCanvas(page, 320, 250);
  await expect.poll(async () => (await read(page)).elements.length).toBe(1);
  await page.keyboard.press("n");
  await expect.poll(async () => (await read(page)).tool).toBe("Sticky");
  await page.mouse.click(700, 250);
  await expect.poll(async () => (await read(page)).elements.length).toBe(2);
  const state = await read(page);
  expect(state.editing).toBeNull();
  for (const note of state.elements) {
    expect(note).toMatchObject({ kind: "Sticky", text: "" });
    expect(note.bounds.max.x - note.bounds.min.x).toBe(180);
    expect(note.bounds.max.y - note.bounds.min.y).toBe(180);
  }
  await quickDrag(page, 400, 330, 480, 430);
  expect((await read(page)).elements[0].bounds.min).toEqual({ x: 400, y: 350 });
  expect((await read(page)).editing).toBeNull();
});

test("phone editing reveals the note without moving it or changing zoom", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 740 });
  await expect.poll(async () => (await read(page)).view.viewport.width).toBe(390);
  await send(page, { op: "view", center: { x: 195, y: 370 }, zoom: 1 });
  await page.keyboard.press("n");
  await expect.poll(async () => (await read(page)).tool).toBe("Sticky");
  await page.mouse.click(280, 540);
  await expect.poll(async () => (await read(page)).elements.length).toBe(1);
  expect(await read(page)).toMatchObject({ editing: null, view: { center: { x: 195, y: 370 } } });
  await page.keyboard.press("Enter");
  await expect.poll(async () => (await read(page)).editing).not.toBeNull();
  await page.keyboard.type("Next step");
  await page.keyboard.press("Enter");
  await expect.poll(async () => (await read(page)).editing).toBeNull();
  const { view, elements: [note] } = await read(page);
  expect(note.bounds.min).toEqual({ x: 280, y: 540 });
  expect(note.text).toBe("Next step");
  expect(view.zoom).toBe(1);
  expect(view.world.max.x - note.bounds.max.x).toBeGreaterThanOrEqual(10);
  expect(view.world.max.y - note.bounds.max.y).toBeGreaterThanOrEqual(65);
});

test("returning from presentation restores the camera with no drawing tool armed", async ({ page }) => {
  await page.keyboard.press("f");
  await quickDrag(page, 180, 160, 780, 560);
  await page.keyboard.press("s");
  await send(page, { op: "settings", repeat: true, reduced_motion: true });
  const before = await read(page);
  expect(before.tool).toBe("Rect");
  await send(page, { op: "toolbar", command: "Present" });
  await expect.poll(async () => (await read(page)).presentation.index).toBe(0);
  await page.keyboard.press("Escape");
  await expect.poll(async () => (await read(page)).presentation.index).toBeNull();
  const after = await read(page);
  expect(after.tool).toBe("Select");
  expect(after.settings.repeat).toBe(false);
  expect(after.view.center).toEqual(before.view.center);
  expect(after.view.zoom).toBe(before.view.zoom);
  await page.mouse.click(1000, 545);
  expect((await read(page)).elements).toEqual(before.elements);
});

test("click a selected shape to rotate, then switch back to resize", async ({ page }) => {
  await send(page, { op: "create", kind: "Rect", fill: 0xff2255aa,
    bounds: { min: { x: 400, y: 300 }, max: { x: 600, y: 400 } } });
  await send(page, { op: "select", ids: [] });
  await waitForFrame(page);
  await doubleClickCanvas(page, 500, 350);
  const id = (await read(page)).elements[0].id;
  await expect.poll(async () => (await read(page)).rotation_owner).toBe(id);
  await quickDrag(page, 600, 350, 500, 450);
  await expect.poll(async () => (await read(page)).elements[0].rotation).toBeCloseTo(Math.PI / 2);
  await page.mouse.click(500, 350);
  await expect.poll(async () => (await read(page)).rotation_owner).toBeNull();
  await quickDrag(page, 500, 450, 500, 510);
  await expect.poll(async () => {
    const { min, max } = (await read(page)).elements[0].bounds;
    return max.x - min.x;
  }).toBeCloseTo(260);
});

test("two separate border clicks, draggable pivot and a third click to resize", async ({ page }) => {
  const { id } = await send(page, { op: "create", kind: "Rect", fill: 0xff2255aa,
    bounds: { min: { x: 400, y: 300 }, max: { x: 600, y: 400 } } });
  await send(page, { op: "select", ids: [] });
  await waitForFrame(page);
  await page.mouse.click(602, 350);
  await expect.poll(async () => (await read(page)).selection).toEqual([id]);
  await page.waitForTimeout(700);
  await page.mouse.click(602, 350);
  await expect.poll(async () => (await read(page)).rotation_owner).toBe(id);
  await quickDrag(page, 500, 350, 400, 300);
  const shape = async () => (await read(page)).elements[0];
  await expect.poll(async () => (await shape()).diagram.pivot).toEqual({ x: 0, y: 0 });
  await quickDrag(page, 600, 300, 400, 500);
  await expect.poll(async () => (await shape()).rotation).toBeCloseTo(Math.PI / 2);
  expect((await shape()).bounds.min.x).toBeCloseTo(250);
  expect((await shape()).bounds.min.y).toBeCloseTo(350);
  await page.mouse.click(300, 400);
  await expect.poll(async () => (await read(page)).rotation_owner).toBeNull();
});

test("two pen clicks reveal the angle dial and draggable rotation center", async ({ page }) => {
  await page.keyboard.press("p");
  await expect.poll(async () => (await read(page)).tool).toBe("Pen");
  await page.mouse.move(400, 300);
  await waitForFrame(page);
  await page.mouse.down();
  await page.mouse.move(500, 400, { steps: 5 });
  await page.mouse.move(600, 300, { steps: 5 });
  await page.mouse.up();
  await expect.poll(async () => (await read(page)).elements.length).toBe(1);
  const { id, points } = (await read(page)).elements[0];
  expect(points.length).toBeGreaterThan(2);
  await page.keyboard.press("v");
  await expect.poll(async () => (await read(page)).tool).toBe("Select");
  await page.mouse.click(450, 350);
  await expect.poll(async () => (await read(page)).selection).toEqual([id]);
  await page.waitForTimeout(700); // Outside the double-click interval.
  await page.mouse.click(450, 350);
  await expect.poll(async () => (await read(page)).rotation_owner).toBe(id);
  await expect.poll(() => pixel(page, 560, 98)).toEqual([35, 37, 58, 255]);
  await quickDrag(page, 500, 350, 400, 300);
  const stroke = async () => (await read(page)).elements[0];
  await expect.poll(async () => (await stroke()).diagram.pivot).toEqual({ x: 0, y: 0 });
  await quickDrag(page, 600, 300, 400, 500);
  await expect.poll(async () => (await stroke()).rotation).toBeCloseTo(Math.PI / 2);
  await page.mouse.click(350, 350);
  await expect.poll(async () => (await read(page)).rotation_owner).toBeNull();
  expect((await read(page)).selection).toEqual([id]);
});

test("record a drawing with the macro buttons and replay it", async ({ page }) => {
  // The dialog recenters after measuring the editor. Wait for the accent
  // inside the left padding of each button before sending its only click.
  const clickAction = async (y) => {
    await expect.poll(() => pixel(page, 320, y)).toEqual([83, 70, 215, 255]);
    await page.mouse.click(320, y, { delay: 50 });
  };
  await page.mouse.click(133, 805, { delay: 50 });
  await clickAction(222); // Record
  const recording = () => send(page, { op: "macro", action: { kind: "read" } });
  await expect.poll(async () => (await recording()).recording).toBe(true);
  await page.keyboard.press("s");
  await quickDrag(page, 400, 300, 600, 400);
  await expect.poll(async () => (await read(page)).elements.length).toBe(1);
  await page.mouse.click(133, 805, { delay: 50 });
  await expect.poll(async () => (await recording()).recording).toBe(false);
  expect((await recording()).source).toContain('"bind"');
  const { scene } = await recording();
  expect((await read(page)).elements.find(e => e.id === scene)?.kind).toBe("Frame");
  await clickAction(681); // Run macro
  await expect.poll(async () => (await read(page)).elements.filter(e => e.kind !== "Frame").length).toBe(2);
});

test("standalone Merge joins three selected shapes including a paper sticker", async ({ page }) => {
  const ids = [];
  for (const [kind, x, fill, text] of [
    ["Rect", 330, 0xff85c9f6, ""],
    ["Ellipse", 525, 0xff36ae92, ""],
    ["Sticky", 720, 0xffffee88, "★"],
  ]) {
    const { id } = await send(page, {
      op: "create", kind, fill, text,
      bounds: { min: { x, y: 260 }, max: { x: x + 235, y: 495 } },
    });
    ids.push(id);
  }
  await send(page, { op: "select", ids });
  await expect.poll(async () => (await read(page)).selection).toEqual(ids);
  await expect.poll(() => pixel(page, 61, 805)).toEqual([83, 70, 215, 255]);
  await page.mouse.click(75, 805, { delay: 50 }); // Merge beside Work area
  await waitForFrame(page);
  await page.mouse.click(83, 758, { delay: 50 }); // Union
  await expect.poll(async () => (await read(page)).elements.length).toBe(1);
  const merged = (await read(page)).elements[0];
  expect(merged.appearance.compound).toBeNull();
  expect(merged.appearance.contours).toHaveLength(1);
  expect(merged.appearance.contours[0][0].length).toBeGreaterThan(8);
  expect(merged.text).toBe("★");
  await send(page, { op: "toolbar", command: "Undo" });
  expect((await read(page)).elements.map(e => e.id)).toEqual(ids);
  expect((await read(page)).selection).toEqual(ids);
});

test("Split disconnected pieces keeps the merged object selected on undo", async ({ page }) => {
  const ids = [];
  for (const [kind, x, text] of [["Rect", 330, ""], ["Ellipse", 625, ""], ["Sticky", 920, "★"]]) {
    const { id } = await send(page, {
      op: "create", kind, text, fill: 0xff85c9f6,
      bounds: { min: { x, y: 260 }, max: { x: x + 235, y: 495 } },
    });
    ids.push(id);
  }
  await send(page, { op: "select", ids });
  await send(page, { op: "toolbar", command: { MergeShapes: "union" } });
  const merged = (await read(page)).elements[0];
  expect(merged.appearance.contours).toHaveLength(3);
  await expect.poll(() => pixel(page, 386, 91)).toEqual([133, 201, 246, 255]);
  await page.mouse.click(540, 620, { delay: 50 });
  await expect.poll(async () => (await read(page)).selection).toEqual([]);
  await page.mouse.click(1050, 360, { delay: 50 });
  await expect.poll(async () => (await read(page)).selection).toEqual([merged.id]);
  await expect.poll(() => pixel(page, 386, 91)).toEqual([133, 201, 246, 255]);
  await page.mouse.click(351, 91, { delay: 50 }); // Split disconnected pieces
  await expect.poll(async () => (await read(page)).selection.length).toBe(3);
  const parts = (await read(page)).elements;
  expect(parts.every(e => e.appearance.contours.length === 1)).toBe(true);
  await send(page, { op: "toolbar", command: "Undo" });
  expect((await read(page)).selection).toEqual([merged.id]);
});

test("selection journey through individual rotation, free resize, undo and group rotation", async ({ page }) => {
  const ids = [];
  for (const x of [300, 500]) {
    const { id } = await send(page, { op: "create", kind: "Rect", fill: 0xff2255aa,
      bounds: { min: { x, y: 300 }, max: { x: x + 100, y: 400 } } });
    ids.push(id);
  }
  await send(page, { op: "select", ids: [] });
  await waitForFrame(page);
  await page.mouse.click(350, 350);
  await expect.poll(async () => (await read(page)).selection).toEqual([ids[0]]);
  await quickDrag(page, 480, 260, 620, 420, { shiftKey: true });
  await expect.poll(async () => (await read(page)).selection).toEqual(ids);
  // Between the shapes and away from every handle.
  await page.mouse.click(425, 300);
  const centers = async () => (await read(page)).selection_pivots.map(p => p.point);
  await expect.poll(centers).toEqual([{ x: 350, y: 350 }, { x: 550, y: 350 }]);
  await quickDrag(page, 600, 350, 450, 500);
  await expect.poll(async () => (await read(page)).selection_angle).toBeCloseTo(Math.PI / 2);
  const turned = await read(page);
  for (const [i, e] of turned.elements.entries()) {
    expect(e.bounds.min.x).toBeCloseTo(300 + 200 * i);
    expect(e.bounds.min.y).toBeCloseTo(300);
    expect(e.rotation).toBeCloseTo(Math.PI / 2);
  }
  await page.keyboard.press("Escape");
  await expect.poll(async () => (await read(page)).rotation_owner).toBeNull();
  expect((await read(page)).selection).toEqual(ids);
  await quickDrag(page, 600, 400, 900, 400);
  const resized = await read(page);
  for (const e of resized.elements) {
    // At 90 degrees local Y is the horizontal axis on screen.
    expect(e.bounds.max.y - e.bounds.min.y).toBeCloseTo(200);
    expect(e.bounds.max.x - e.bounds.min.x).toBeCloseTo(100);
  }
  const toolbar = command => send(page, { op: "toolbar", command });
  await toolbar("Undo");
  expect((await read(page)).selection).toEqual(ids);
  expect((await read(page)).elements).toEqual(turned.elements);
  await toolbar("Group");
  await toolbar("RotationHandles");
  await expect.poll(centers).toEqual([{ x: 450, y: 350 }]);
  await quickDrag(page, 600, 350, 450, 500);
  for (const [i, e] of (await read(page)).elements.entries()) {
    expect(e.bounds.min.x).toBeCloseTo(400);
    expect(e.bounds.min.y).toBeCloseTo(200 + 200 * i);
  }
});

test("empty intersection keeps an editable frame without painting a rectangle", async ({ page }) => {
  const background = await pixel(page, 350, 350);
  const ids = [];
  for (const x of [300, 500]) {
    const { id } = await send(page, { op: "create", kind: "Rect", fill: 0xffff0000,
      bounds: { min: { x, y: 300 }, max: { x: x + 100, y: 400 } } });
    ids.push(id);
  }
  await send(page, { op: "select", ids });
  await expect.poll(() => pixel(page, 350, 350)).not.toEqual(background);
  await send(page, { op: "toolbar", command: { MergeShapes: "intersect" } });
  await expect.poll(() => pixel(page, 350, 350)).toEqual(background);
  const empty = await read(page);
  expect(empty.elements).toHaveLength(1);
  expect(empty.elements[0].appearance.contours).toEqual([]);
  expect(empty.selection).toEqual([empty.elements[0].id]);
  await quickDrag(page, 350, 350, 350, 450);
  expect((await read(page)).elements[0].bounds.min.y).toBeCloseTo(400);
  await quickDrag(page, 600, 500, 700, 500);
  expect((await read(page)).elements[0].bounds.max.x).toBeCloseTo(700);
  await send(page, { op: "toolbar", command: "Undo" });
  await send(page, { op: "toolbar", command: "Undo" });
  await send(page, { op: "toolbar", command: "Undo" });
  expect((await read(page)).selection).toEqual(ids);
  await expect.poll(() => pixel(page, 350, 350)).not.toEqual(background);
});

test("scene console keeps a binding and turns its edits into animation keys", async ({ page }) => {
  await page.mouse.click(183, 805, { delay: 60 });
  await waitForFrame(page);
  await waitForFrame(page);
  const enter = async source => {
    await page.keyboard.insertText(source);
    await waitForFrame(page);
    await page.keyboard.press("Enter");
    await waitForFrame(page);
  };
  await enter('let card = rect(300, 240, 150, 100, "#4877e9")');
  await expect.poll(async () => (await read(page)).elements.length).toBe(1);
  await send(page, { op: "macro", action: { kind: "start" } });
  await enter("card.move(150, 0).rotate(45)");
  await expect.poll(async () => (await read(page)).elements[0].rotation).toBeCloseTo(Math.PI / 4);
  const clip = await send(page, { op: "macro", action: { kind: "stop" } });
  expect(clip.animation_attached).toBe(true);
  expect(clip.animation).toContain("at 800 1 0 0 0 linear");
  const { elements } = await read(page);
  expect(elements.find(e => e.id === clip.scene).script).toBe(clip.animation);
  expect(elements.find(e => e.kind === "Rect").bounds.min.x).toBe(450);
});

test("acute merged borders stay near the rotated contour", async ({page}) => {
  const script = source => send(page, {op: "macro", action: {kind: "eval", source}});
  await script(`
    let a = rect(500,340,330,160,"#3388aa").stroke("#000000",0)
    let b = rect(500,340,330,160,"#1188cc").stroke("#000000",0).rotate(1)
    select(a,b)
    merge("exclude")
    let c = selected()
    let d = rect(880,380,55,80,"#5599aa").stroke("#000000",0).rotate(32)
    select(c,d)
    merge("union")
    let e = selected()
    e.rotate(19)
  `);
  await script('e.stroke("#ff0022",10)');
  await send(page, {op:"select",ids:[]});
  // Inspect the painted pixels. A valid document can still generate an
  // unbounded miter when two edges have nearly opposite normals.
  await expect.poll(async () => {
    const png = (await page.screenshot()).toString("base64");
    return page.evaluate(async data => {
      const bitmap = await createImageBitmap(await (await fetch("data:image/png;base64," + data)).blob());
      const ctx = new OffscreenCanvas(bitmap.width, bitmap.height).getContext("2d");
      ctx.drawImage(bitmap, 0, 0);
      bitmap.close();
      const {data: rgba, width} = ctx.getImageData(0, 0, 1360, 840);
      let border = 0, outside = 0;
      for (let i=0; i<rgba.length; i+=4) {
        if (rgba[i] < 235 || rgba[i+1] > 28 || rgba[i+2] > 60) continue;
        const x = i/4 % width, y = Math.floor(i/4 / width);
        if (y < 130 || y > 720 || x < 90 || x > 1280) continue;
        if (x<460 || x>995 || y<245 || y>600) outside++;
        else border++;
      }
      return {visible:border>1000, outside};
    }, png);
  }).toEqual({visible:true, outside:0});
});

function workspaceClick(page) {
  return async (x,y) => {
    await page.mouse.move(x,y);
    await read(page);
    await waitForFrame(page);
    await page.mouse.click(x,y,{delay:50});
    await waitForFrame(page);
  };
}

test("canvas tabs keep scene positions and share board edits", async ({page}) => {
  const {frames} = await send(page, {op:"insert_template", template:"OceanExplorer"});
  await expect.poll(async () => (await read(page)).view.transitioning).toBe(false);
  const initial = await read(page);
  const tabs = async () => (await read(page)).workspace.canvas;
  const click = workspaceClick(page);
  await click(824,805);
  await expect.poll(async () => (await read(page)).panel).toBe("Scenes");
  await click(1100,395);
  await expect.poll(async () => (await tabs()).active).toBe(2);
  await send(page,{op:"view",center:{x:55,y:219},zoom:1.75});
  await click(1100,499);
  await expect.poll(async () => (await tabs()).tabs.map(t=>t.scene)).toEqual([null,frames[1],frames[2]]);
  await click(310,805);
  await expect.poll(async () => (await read(page)).selection).toEqual(initial.selection);
  expect((await read(page)).view.center).toEqual(initial.view.center);
  await click(450,805);
  await expect.poll(async () => (await read(page)).view.center.x).toBeCloseTo(55);
  expect((await read(page)).view.zoom).toBeCloseTo(1.75);
  await click(763,805);
  await expect.poll(async () => (await tabs()).tabs.length).toBe(4);
  const {id} = await send(page,{op:"create",kind:"Rect",bounds:{min:{x:15,y:60},max:{x:80,y:110}}});
  await page.mouse.move(308,805);
  await page.mouse.down();
  await page.mouse.move(655,805,{steps:10});
  await page.mouse.up();
  await expect.poll(async () => (await tabs()).tabs.map(t=>t.id)).toEqual([2,3,4,1]);
  await click(663,805);
  await expect.poll(async () => (await tabs()).active).toBe(1);
  expect((await read(page)).elements.some(e=>e.id===id)).toBe(true);
});

test("console sessions isolate bindings and both tool windows restore their geometry", async ({page}) => {
  const workspace = async () => (await read(page)).workspace;
  const click = workspaceClick(page);
  const drag = async (x,y,dx,dy) => {
    await page.mouse.move(x,y);
    await waitForFrame(page);
    await page.mouse.down();
    await page.mouse.move(x+dx,y+dy,{steps:8});
    await page.mouse.up();
    await waitForFrame(page);
  };
  for (const [key,x,y] of [["scenes_window",1094,36],["console_window",183,805]]) {
    const rect = async () => (await workspace())[key].rect;
    await click(x,y);
    await expect.poll(rect).not.toBeNull();
    const [left,top] = await rect();
    await drag(left+136,top+28,-130,0);
    await expect.poll(async () => (await rect())[0]).toBeLessThan(left-80);
    const [, ,right,bottom] = await rect();
    await drag(right-4,bottom-4,74,-54);
    await expect.poll(async () => (await rect())[2]).toBeGreaterThan(right+35);
    const original = await rect();
    await click(original[2]-54,original[1]+28);
    await expect.poll(async () => (await rect())[0]).toBeLessThan(12);
    const large = await rect();
    await click(large[2]-82,large[1]+28);
    await expect.poll(async () => (await workspace())[key].minimized).toBe(true);
    await click(key==="scenes_window"?824:x,805);
    await expect.poll(async () => (await workspace())[key].minimized).toBe(false);
    await click(large[2]-54,large[1]+28);
    await expect.poll(rect).toEqual(original);
    if (key==="scenes_window") await click(original[2]-26,original[1]+28);
  }
  const [left,top,right] = (await workspace()).console_window.rect;
  const run = source => send(page,{op:"macro",action:{kind:"eval",source}});
  await run("let n = 21");
  await click(right-60,top+65);
  await expect.poll(async () => (await workspace()).console.active).toBe(2);
  await run("let n = 42");
  await click(left+46,top+65);
  await expect.poll(async () => (await workspace()).console.active).toBe(1);
  expect((await run("print(n)")).output).toEqual(["21"]);
  await click(left+153,top+65);
  await expect.poll(async () => (await workspace()).console.active).toBe(2);
  expect((await run("print(n)")).output).toEqual(["42"]);
});

test("canvas tabs suspend and resume the scene code editor", async ({ page }) => {
  const click = workspaceClick(page);
  const before = await read(page);
  const {id} = await send(page,{op:"create_animation"});
  await send(page,{op:"edit_presentation",id,editor:"code"});
  const editor = async () => (await read(page)).authoring.animation_editor;
  const draft = await editor();
  expect(draft.id).toBe(id);
  await expect.poll(async () => (await read(page)).workspace.canvas.tabs[1].draft).toBe(true);
  await click(320,805);
  await expect.poll(editor).toBeNull();
  expect((await read(page)).selection).toEqual(before.selection);
  expect((await read(page)).view.center).toEqual(before.view.center);
  await click(450,805);
  await expect.poll(editor).toEqual(draft);
});

test("plant studio creates editable growth, wind and fractal scenes", async ({page}) => {
  const click = workspaceClick(page);
  await send(page,{op:"settings",reduced_motion:true});
  await click(1094,36);
  await expect.poll(async () => (await read(page)).workspace.scenes_window.rect).not.toBeNull();
  await click(1206,96);
  await expect.poll(() => pixel(page, 260, 234)).toEqual([242,239,223,255]);
  await page.keyboard.press("Escape");
  await waitForFrame(page);
  const recipes=(await send(page,{op:"plant_presets"})).recipes;
  expect(recipes.length).toBeGreaterThanOrEqual(20);
  const create = async source => (await send(page,{op:"macro",action:{kind:"eval",source}})).selection[0];
  const growth = await create('plant("Sunflower")');
  const wind = await create('plant("English oak", "wind")');
  const zoom = await create('command({"op":"create_mandelbrot"})');
  const script = async id => (await send(page,{op:"get_script",id})).script;
  expect(await script(growth)).toContain("grow ");
  expect(await script(wind)).toContain("loop repeat");
  expect(await script(zoom)).toContain("mandelbrot(");
  expect((await read(page)).workspace.canvas.tabs.map(t=>t.scene)).toEqual([null,growth,wind,zoom]);
  const index=(await read(page)).presentation.path.indexOf(wind);
  await send(page,{op:"toolbar",command:{BeginPresentation:index}});
  await expect.poll(async () => (await read(page)).presentation.animation?.duration_ms).toBe(12000);
});

test("actions log copies executable undo without writing to either REPL", async ({page}) => {
  await page.evaluate(() => {
    Clipboard.prototype.writeText = async text => { window.copiedCode = text; };
  });
  const click = workspaceClick(page);
  const state = async () => (await read(page)).workspace;
  const evaluate = source => send(page, {op:"macro", action:{kind:"eval",source}});
  const copied = () => page.evaluate(() => window.copiedCode);
  await click(222,805);
  await expect.poll(async () => (await state()).code.open).toBe(true);
  expect((await state()).console_open).toBe(false);
  await click(183,805);
  await expect.poll(async () => (await state()).console_open).toBe(true);
  await click(930,640);
  await page.keyboard.insertText("let keep = 16");
  await waitForFrame(page);
  await click(1280,415);
  await expect.poll(async () => (await state()).console.active).toBe(2);
  await click(930,640);
  await page.keyboard.insertText("let keep = 32");
  await waitForFrame(page);
  await evaluate("rect(660,200,100,100)\nmove(50,0)");
  await click(487,195);
  await expect.poll(async () => (await state()).code.lines).toBe(0);
  await click(35,614);
  await expect.poll(async () => (await read(page)).elements[0].bounds.min.x).toBe(660);
  expect((await state()).code.lines).toBe(1);
  await click(115,259);
  await expect.poll(copied).toBe("undo()");
  const line = await copied();
  await click(1070,710); // Copy REPL input independently.
  await expect.poll(copied).toBe("let keep = 32");
  await click(903,415);
  await expect.poll(async () => (await state()).console.active).toBe(1);
  await click(1070,710);
  await expect.poll(copied).toBe("let keep = 16");
  await click(930,640);
  await page.keyboard.press("ControlOrMeta+a");
  await page.keyboard.insertText(line);
  await waitForFrame(page);
  expect((await read(page)).elements).toHaveLength(1);
  await page.keyboard.press("Enter");
  await expect.poll(async () => (await read(page)).elements).toHaveLength(0);
  await page.keyboard.insertText("redo()");
  await waitForFrame(page);
  await page.keyboard.press("Enter");
  await expect.poll(async () => (await read(page)).elements).toHaveLength(1);
  await click(518,195);
  await expect.poll(copied).toMatch(/^undo\(\)\nworkspace\(.+\)\nundo\(\)\nredo\(\)$/);
});

test("workspace code exposes board JSON and independent scene and shader sources",async ({page})=>{
  const click = workspaceClick(page);
  await page.evaluate(() => {
    Clipboard.prototype.writeText = async text => { window.copiedCode = text; };
  });
  const copied = () => page.evaluate(() => window.copiedCode);
  const source = async pageName => {
    await send(page,{op:"workspace",action:{source:pageName}});
    await expect.poll(async () => (await read(page)).workspace.code.page).toEqual(pageName);
    await waitForFrame(page);
    await click(485,195);
  };
  const {id} = await send(page,{op:"create_animation",name:"Orbit"});
  const shader="return vec3(uv.x, uv.y, 0.6);";
  const shape=await send(page,{op:"create_shader",source:shader});
  await source("board");
  await expect.poll(copied).toContain('"title"');
  const board=JSON.parse(await copied());
  expect(board.elements.find(e=>e.id===id).text).toBe("Orbit");
  const script=board.elements.find(e=>e.id===id).script;
  await source({script:id});
  await expect.poll(copied).toBe(script);
  await source({shader:[shape.id,[],false,0]});
  await expect.poll(copied).toBe(shader);
  await send(page,{op:"macro",action:{kind:"eval",source:'workspace({"layout":{"name":"code","rect":[160,240,600,580]}})'}});
  await waitForFrame(page);
  await expect.poll(async () => (await read(page)).workspace.code.window.rect).toEqual([160,240,600,580]);
  expect((await read(page)).workspace.console_open).toBe(false);
});

test("idle redraws and automatic window layout leave the actions log alone", async ({page}) => {
  const click = workspaceClick(page);
  const state = async () => (await read(page)).workspace;
  await page.evaluate(() => {
    Clipboard.prototype.writeText = async text => { window.copiedCode = text; };
  });
  await click(222,805);
  await click(183,805);
  await send(page,{op:"panel",tab:"Scenes"});
  await expect.poll(async () => (await state()).scenes_window.rect).not.toBeNull();
  await click(487,195);
  await expect.poll(async () => (await state()).code.lines).toBe(0);
  for (const width of [1120, 980, 910]) {
    await page.setViewportSize({width,height:720});
    await expect.poll(async () => (await state()).console_window.rect[2]).toBeLessThan(width);
    await waitForFrame(page);
    expect((await state()).code.lines).toBe(0);
  }
  await page.setViewportSize({width:1360,height:840});
  await send(page,{op:"panel",tab:null});
  await send(page,{op:"workspace",action:{window:{name:"repl",state:"close"}}});
  await waitForFrame(page);
  await click(487,195);
  await expect.poll(async () => (await state()).code.lines).toBe(0);
  await page.mouse.move(222,158);
  await waitForFrame(page);
  await page.mouse.down();
  await page.mouse.move(382,188,{steps:10});
  await page.mouse.up();
  await expect.poll(async () => (await state()).code.window.rect[0]).toBeGreaterThan(170);
  await waitForFrame(page);
  const {code} = await state();
  expect(code.lines).toBe(1);
  const rect = code.window.rect;
  await click(rect[2]-36,rect[1]+65);
  const copied = () => page.evaluate(() => window.copiedCode);
  await expect.poll(copied).toMatch(/^workspace\(.+\)$/);
  expect(JSON.parse((await copied()).slice(10,-1))).toEqual({layout:{name:"code",rect}});
  for (let i=0; i<5; i++) {
    await waitForFrame(page);
    expect((await state()).code.lines).toBe(1);
  }
});

test("redrawing updates one declaration without panel or extra movement calls", async ({page}) => {
  await page.evaluate(() => { Clipboard.prototype.writeText = async s => { window.code = s; }; });
  const click = workspaceClick(page);
  await click(222,805);
  await click(487,195);
  const lines = async () => (await read(page)).workspace.code.lines;
  await expect.poll(lines).toBe(0);
  await page.keyboard.press("s");
  await expect.poll(async () => (await read(page)).tool).toBe("Rect");
  await quickDrag(page,680,320,880,440);
  await expect.poll(lines).toBe(2);
  await quickDrag(page,770,380,810,410);
  await expect.poll(async () => (await read(page)).elements[0].bounds.min).toEqual({x:720,y:350});
  await quickDrag(page,920,470,960,495,{ctrlKey:true});
  await expect.poll(async () => (await read(page)).elements[0].bounds.max).toEqual({x:960,y:495});
  expect(await lines()).toBe(2);
  await click(518,195);
  await expect.poll(() => page.evaluate(() => window.code)).toMatch(/^tool\("Rect"\)\nrect\(720, 350, 240, 145,/);
});

test("Bézier controls, reversible freehand curves and a single brush cut", async ({page}) => {
  const tool = async (key, name) => {
    await page.keyboard.press(key);
    await expect.poll(async () => (await read(page)).tool).toBe(name);
  };
  const elements = async () => (await read(page)).elements;
  await tool("b","Bezier");
  await quickDrag(page,620,450,620,170);
  expect(await elements()).toHaveLength(0);
  await quickDrag(page,1040,450,1040,170);
  await expect.poll(async () => (await elements())[0].diagram.stroke_curve).toBe("Bezier");
  expect((await elements())[0].points).toEqual([{x:620,y:450},{x:620,y:170},{x:1040,y:170},{x:1040,y:450}]);
  await tool("p","Pen");
  await page.mouse.move(625,530);
  await waitForFrame(page);
  await page.mouse.down();
  await page.mouse.move(830,610,{steps:8});
  await page.mouse.move(1035,530,{steps:8});
  await page.mouse.up();
  await expect.poll(async () => (await elements()).length).toBe(2);
  const original=await elements();
  const run = source => send(page,{op:"macro",action:{kind:"eval",source}});
  await run("smooth(2)");
  expect((await elements())[1].diagram.stroke_curve).toBe("Smooth");
  await run("unsmooth(2)");
  expect((await elements())[1].points).toEqual(original[1].points);
  await tool("e","Eraser");
  await quickDrag(page,831,130,831,670);
  await expect.poll(async () => (await elements()).map(e=>e.appearance?.contours.length)).toEqual([2,2]);
  expect((await elements()).map(e=>e.id)).toEqual(original.map(e=>e.id));
  await run("undo()");
  expect(await elements()).toEqual(original);
});

test("path shaders stay with their owner across stacking changes", async ({ page }) => {
  const run = source => send(page, { op: "macro", action: { kind: "eval", source } });
  await run(`let a = bezier(300,400,480,400,720,400,900,400,"#FFFFFF",14)
effect(a,"glow")
let b = rect(550,340,100,120,"#113399")
effect(b,"fire")
select()`);
  const blue = [17, 51, 153, 255];
  await expect.poll(() => pixel(page, 600, 400)).toEqual(blue);
  const cyan = async x => {
    const [red, green, blue] = await pixel(page, x, 400);
    return red > 205 && green > 225 && blue > 245;
  };
  await expect.poll(() => cyan(440)).toBe(true);
  await run('select(a)\ncommand({"op":"toolbar","command":"BringToFront"})\nselect()');
  await expect.poll(() => cyan(600)).toBe(true);
  const lines = (await read(page)).workspace.code.lines;
  for (let i = 0; i < 4; i++) await waitForFrame(page);
  expect((await read(page)).workspace.code.lines).toBe(lines);
  await run('select(b)\ncommand({"op":"toolbar","command":"BringToFront"})\nselect()');
  await expect.poll(() => pixel(page, 600, 400)).toEqual(blue);
});

test("edit both Bézier tangents and endpoints after drawing and reselecting", async ({ page }) => {
  await page.keyboard.press("b");
  await expect.poll(async () => (await read(page)).tool).toBe("Bezier");
  await quickDrag(page, 620, 450, 620, 170);
  await quickDrag(page, 1040, 450, 1040, 170);
  await expect.poll(async () => (await read(page)).tool).toBe("Select");
  const created = await read(page);
  const { id, points } = created.elements[0];
  expect(created.selection).toEqual([id]);
  const curve = async () => (await read(page)).elements.find(e => e.id === id);
  const edit = async (index, x, y) => {
    const p = points[index];
    await quickDrag(page, p.x, p.y, x, y);
    points[index] = { x, y };
    await expect.poll(async () => (await curve()).points).toEqual(points);
  };
  // All four points initially coincide with ordinary resize corners.
  await edit(1, 710, 210);
  expect((await read(page)).workspace.code.lines).toBe(created.workspace.code.lines);
  await page.mouse.click(550, 630);
  await expect.poll(async () => (await read(page)).selection).toEqual([]);
  await page.mouse.click(864, 255);
  await expect.poll(async () => (await read(page)).selection).toEqual([id]);
  await send(page, { op: "create_shader", id, effect: "glow" });
  await edit(2, 960, 155);
  await edit(0, 560, 490);
  const before = await curve();
  await edit(3, 1100, 565);
  const after = await curve();
  expect(after.bounds).toEqual({ min: { x: 560, y: 155 }, max: { x: 1100, y: 565 } });
  expect(after.appearance).toEqual(before.appearance);
  await send(page, { op: "toolbar", command: "Undo" });
  expect(await curve()).toEqual(before);
  await send(page, { op: "toolbar", command: "Redo" });
  expect(await curve()).toEqual(after);
});

test("Actions filter hides selections and restores the retained transcript", async ({ page }) => {
  await page.evaluate(() => { Clipboard.prototype.writeText = async s => { window.code = s; }; });
  const click = workspaceClick(page);
  const copied = () => page.evaluate(() => window.code);
  await click(222, 805);
  await click(487, 195);
  const { id } = await send(page, {
    op: "create", kind: "Rect", bounds: { min: { x: 650, y: 300 }, max: { x: 800, y: 400 } },
  });
  await send(page, { op: "select", ids: [id] });
  await click(423, 195);
  await click(425, 278);
  await click(130, 222);
  await send(page, { op: "select", ids: [] });
  await click(518, 195);
  await expect.poll(copied).toMatch(/^rect\([^\n]+\)$/);
  const visible = await copied();
  expect((await read(page)).workspace.code.lines).toBe(3);
  await click(423, 195);
  await click(544, 232);
  await click(130, 222);
  await click(518, 195);
  await expect.poll(copied).toBe(visible + "\nselect(" + id + ")\nselect()");
  expect((await read(page)).workspace.console_open).toBe(false);
});

test("Bézier endpoints snap to another path or move freely with Control", async ({ page }) => {
  const source = 'bezier(300,450,300,170,700,170,700,450,"#336699",6)\nbezier(820,500,885,350,930,350,1000,500,"#4466ff",6)';
  await send(page, { op: "macro", action: { kind: "eval", source } });
  const endpoint = async () => (await read(page)).elements[1].points[0];
  await quickDrag(page, 820, 500, 703, 453);
  await expect.poll(endpoint).toEqual({ x: 700, y: 450 });
  await quickDrag(page, 700, 450, 503, 243, { ctrlKey: true });
  await expect.poll(endpoint).toEqual({ x: 503, y: 243 });
  await quickDrag(page, 503, 243, 500, 236);
  await expect.poll(endpoint).toEqual({ x: 500, y: 240 });
});

test("emoji picker inserts tightly fitted vector artwork", async ({ page }) => {
  await page.mouse.click(37, 473);
  await expect.poll(async () => (await read(page)).panel).toBe("Stickers");
  await waitForFrame(page);
  await page.mouse.click(107, 171);
  await expect.poll(async () => (await read(page)).elements.length).toBe(1);
  const { elements: [face], selection } = await read(page);
  expect(selection).toEqual([face.id]);
  expect(face.kind).toBe("Rect");
  const points = face.appearance.contours.flat(2);
  for (const axis of ["x", "y"]) {
    expect(Math.min(...points.map(p => p[axis]))).toBe(0);
    expect(Math.max(...points.map(p => p[axis]))).toBe(1);
  }
  expect(face.bounds.max.x - face.bounds.min.x).toBeCloseTo(80);
  expect(face.bounds.max.y - face.bounds.min.y).toBeLessThan(80);
  await send(page, {op:"toolbar",command:"Undo"});
  expect((await read(page)).elements).toHaveLength(0);
});

test("robot setup copies the hosted OAuth URL and client instructions", async ({ page }) => {
  await page.evaluate(() => { Clipboard.prototype.writeText = async s => { window.setupCommands = s; }; });
  const click = workspaceClick(page);
  const copied = () => page.evaluate(() => window.setupCommands);
  await click(446, 35);
  await expect(page).toHaveURL(/#ai$/);
  await click(883, 253);
  await expect.poll(copied).toBe("https://paint.dev.e6qu.dev/api/v1/account/mcp");
  await click(541, 361);
  await expect(page).toHaveURL(/#ai\/codex$/);
  await click(883, 253);
  await expect.poll(copied).toBe("codex -c mcp_oauth_callback_port=17653 mcp add e6paint-cloud --url https://paint.dev.e6qu.dev/api/v1/account/mcp --oauth-client-id e6paint-mcp");
  await click(699, 361);
  await expect(page).toHaveURL(/#ai\/pi$/);
  await click(883, 253);
  await expect.poll(copied).toBe("pi mcp add e6paint-cloud --url https://paint.dev.e6qu.dev/api/v1/account/mcp --oauth-client-id e6paint-mcp --oauth-callback-port 17653\npi mcp login e6paint-cloud");
  await click(770, 361);
  await expect(page).toHaveURL(/#ai\/opencode$/);
  await click(883, 253);
  await expect.poll(copied).toContain('"client_id":"e6paint-mcp"');
  expect(JSON.parse(await copied()).mcp.servers["e6paint-cloud"].url).toBe("https://paint.dev.e6qu.dev/api/v1/account/mcp");
  await page.goBack();
  await expect(page).toHaveURL(/#ai\/pi$/);
  await click(883, 253);
  await expect.poll(copied).toContain("pi mcp login e6paint-cloud");
});
