const { test, expect } = require("@playwright/test");
const { modKey, waitForFrame } = require("./helpers");

const portrait = { width: 360, height: 780 };
const landscape = { width: 780, height: 360 };
const command = (page, body) => page.evaluate(cmd => window.e6paint.command(cmd), body);
const read = page => command(page, { op: "read" });

async function open(page, address) {
  await page.goto(address);
  await page.waitForFunction(() => window.e6paint && document.querySelector("#startup").hidden);
  await waitForFrame(page);
}

async function checkStage(page, size) {
  await expect.poll(async () => (await read(page)).view.viewport).toEqual({
    width: size.width * 2, height: size.height * 2,
  });
  await expect.poll(async () => (await read(page)).view.transitioning).toBe(false);
  // Sample the middle third, away from the editor chrome. A working command
  // queue and a visible canvas alone cannot detect an empty scene.
  const colors = await page.evaluate(async () => {
    const { base64 } = await window.e6paint.command({ op: "screenshot", scope: "editor" });
    const blob = new Blob([Uint8Array.from(atob(base64), c => c.charCodeAt(0))], { type: "image/png" });
    const image = await createImageBitmap(blob);
    const ctx = new OffscreenCanvas(90, 90).getContext("2d");
    ctx.drawImage(image, 0, 0, 90, 90);
    image.close();
    const pixels = ctx.getImageData(20, 30, 50, 30).data;
    return new Set(new Uint32Array(pixels.buffer)).size;
  });
  expect(colors).toBeGreaterThan(5);
}

test.beforeEach(async ({ page }) => {
  await page.addInitScript(() => {
    Object.defineProperty(navigator, "gpu", { value: undefined });
  });
});

test("every catalog demo opens directly and survives rotation", async ({ page }) => {
  const errors = [];
  page.on("pageerror", error => errors.push(error.message));
  await open(page, "/?demo=1");
  const { templates } = await command(page, { op: "templates" });
  expect(templates.length).toBeGreaterThanOrEqual(20);
  for (const { slug, category } of templates) {
    await test.step(slug, async () => {
      const story = ["Presentations", "Animation", "Scenes"].includes(category);
      await page.setViewportSize(portrait);
      await open(page, "/?demo=1&case=" + slug + "#demo/" + slug + "/iris" + (story ? "/slide/1" : ""));
      const state = await read(page);
      expect(state.elements.length).toBeGreaterThan(1);
      if (story) expect(state.presentation.index).not.toBeNull();
      await checkStage(page, portrait);
      await page.setViewportSize(landscape);
      await checkStage(page, landscape);
      expect(errors).toEqual([]);
    });
  }
});

test("Shader Lab deep links preserve the playhead through rotation and linked playback", async ({ page }) => {
  await open(page, "/?demo=1#demo/shader-lab/iris/slide/2/time/3800");
  const clip = async () => (await read(page)).presentation.animation;
  const paused = { cue: "Eclipse", time_ms: 3800, playing: false };
  await expect.poll(clip).toMatchObject(paused);
  await checkStage(page, portrait);
  await page.setViewportSize(landscape);
  await checkStage(page, landscape);
  await expect.poll(clip).toMatchObject(paused);
  await command(page, { op: "toolbar", command: { Animation: { time_ms: 9850, playing: true } } });
  await expect.poll(async () => (await clip())?.cue).toBe("Isobaths");
  await checkStage(page, landscape);
  const toolbar = body => command(page, { op: "toolbar", command: body });
  const effects = [
    "Fire", "Ink", "Fog", "Terrain", "Aurora", "Dissolve", "Caustics", "Chrome",
    "Metaballs", "Kaleido", "Warp", "Radar", "Circuit", "Halftone", "Rain", "Arcs", "Tunnel",
  ];
  for (const [index, cue] of effects.entries()) {
    await test.step(cue, async () => {
      await toolbar({ BeginPresentation: index + 3 });
      await toolbar({ Animation: { time_ms: 2600, playing: false } });
      await expect.poll(clip).toMatchObject({ cue, time_ms: 2600, playing: false });
      await checkStage(page, landscape);
    });
  }
});

test("tap Edit code, change the shader, and save it from a phone", async ({ page }) => {
  await open(page, "/?demo=1#demo/shader-lab/iris/slide/1/time/4000");
  const { frame: id } = (await read(page)).presentation.animation;
  const source = async () => (await command(page, { op: "get_script", id })).script;
  const original = await source();

  await page.touchscreen.tap(222, 84); // Edit code
  await expect.poll(async () => (await read(page)).authoring.animation_editor?.id).toBe(id);
  await expect(page).toHaveURL(/[?&]draft=/);
  await waitForFrame(page);
  await page.touchscreen.tap(120, 450); // Code text
  await page.waitForFunction(() => document.activeElement?.tagName === "INPUT");
  await page.keyboard.press(modKey + "+a");
  const surface = (await read(page)).elements.find(e => e.frame === `el_${id}`
    && e.kind === "Rect" && !e.text);
  const draft = `frame ${id}
cue 0 Phone variation
shader ${surface.id} 0 1000
return vec3(1,0,1);
end`;
  await page.keyboard.type(draft);
  await expect.poll(async () => (await read(page)).authoring.animation_editor?.source).toBe(draft);
  expect(await source()).toBe(original);
  await page.touchscreen.tap(270, 722); // Save animation
  await expect.poll(source).toBe(draft);
  await expect.poll(async () => (await read(page)).authoring.copy_saving).toBe(false);

  await page.reload();
  await page.waitForFunction(() => window.e6paint && document.querySelector("#startup").hidden);
  await waitForFrame(page);
  await expect.poll(source).toBe(draft);
  await command(page, { op: "toolbar", command: "Present" });
  await expect.poll(async () => (await read(page)).presentation.animation?.cue).toBe("Phone variation");
});

test("tap play, advance, go back and return to the board", async ({ page }) => {
  await open(page, "/?demo=1");
  await page.touchscreen.tap(308, 328);
  await expect.poll(async () => (await read(page)).presentation.index).toBe(0);
  await checkStage(page, portrait);
  await page.touchscreen.tap(72, 447);
  await expect.poll(async () => (await read(page)).presentation.index).toBe(1);
  await page.touchscreen.tap(119, 742);
  await expect.poll(async () => (await read(page)).presentation.index).toBe(0);
  await page.touchscreen.tap(289, 742);
  await expect.poll(async () => (await read(page)).presentation.index).toBeNull();
});

test("pinching with a shape tool active never places a shape", async ({ page, browserName }) => {
  await open(page, "/?demo=1#demo/kanban/iris");
  await page.keyboard.press("s");
  await expect.poll(async () => (await read(page)).tool).toBe("Rect");
  const before = await read(page);
  const session = browserName === "chromium" ? await page.context().newCDPSession(page) : null;
  let previous = [];
  async function fingers(type, xs) {
    if (session) {
      await session.send("Input.dispatchTouchEvent", {
        type,
        touchPoints: xs.map((x, id) => ({ x, y: 430, id })),
      });
    } else {
      // Firefox has no CDP multi-touch dispatch. Exercise the DOM input path.
      await page.evaluate(({type, xs, previous}) => {
        const target = document.querySelector("canvas");
        const touch = (clientX, identifier) => new Touch({ target, identifier, clientX, clientY: 430 });
        const touches = xs.map(touch);
        const changedTouches = type === "touchEnd" ? previous.map(touch) :
          type === "touchStart" ? touches.slice(previous.length) : touches;
        target.dispatchEvent(new TouchEvent(type.toLowerCase(), {
          bubbles: true, cancelable: true, touches, targetTouches: touches, changedTouches,
        }));
      }, {type, xs, previous});
      previous = xs;
    }
    await waitForFrame(page);
  }
  await fingers("touchStart", [145]);
  await fingers("touchStart", [145, 215]);
  await fingers("touchMove", [120, 240]);
  await fingers("touchMove", [95, 265]);
  await fingers("touchEnd", []);
  const after = await read(page);
  expect(after.view.zoom).toBeGreaterThan(before.view.zoom * 1.5);
  expect(after.elements).toEqual(before.elements);
  expect(after.tool).toBe("Rect");
  await page.touchscreen.tap(191, 320);
  await expect.poll(async () => (await read(page)).elements.length).toBe(before.elements.length + 1);
});

test("a missing graphics context reports an actionable startup error", async ({ page }) => {
  await page.addInitScript(() => {
    const getContext = HTMLCanvasElement.prototype.getContext;
    HTMLCanvasElement.prototype.getContext = function(type, ...rest) {
      return type === "webgl2" ? null : getContext.call(this, type, ...rest);
    };
  });
  await page.goto("/?demo=1");
  await expect(page.locator("#startup")).toContainText("WebGL 2");
  await expect(page.getByRole("button", { name: "Try again" })).toBeVisible();
});

test("rotation keeps a fitted template clear of the drawing rail", async ({ page }) => {
  await page.setViewportSize(landscape);
  await open(page, "/?demo=1#demo/kanban/iris");
  await checkStage(page, landscape);
  const narrow = { width: 320, height: 640 };
  await page.setViewportSize(narrow);
  await checkStage(page, narrow);
  const { view, elements, selection } = await read(page);
  const frame = elements.find(e => e.id === selection[0]);
  const x = p => (p.x - view.world.min.x) * view.zoom / view.pixels_per_point;
  expect(x(frame.bounds.min)).toBeGreaterThan(60);
  expect(x(frame.bounds.max)).toBeLessThan(320);
});

test("the idle gallery leaves most display frames untouched", async ({ page }) => {
  await page.addInitScript(() => {
    window.paints = 0;
    const gl = WebGL2RenderingContext.prototype;
    const clear = gl.clear;
    gl.clear = function(...args) {
      window.paints++;
      return clear.apply(this, args);
    };
  });
  await open(page, "/?demo=1");
  const frames = await page.evaluate(async () => {
    // Exclude the opening transition from the idle sample.
    await new Promise(resolve => setTimeout(resolve, 600));
    window.paints = 0;
    for (let i = 0; i < 30; i++) await new Promise(requestAnimationFrame);
    return window.paints;
  });
  expect(frames).toBeLessThan(15);
});

test("play an animated demo, rotate during playback and pause", async ({ page }) => {
  await open(page, "/?demo=1#demo/launch-sequence/iris/slide/1/time/20600");
  const clip = async () => (await read(page)).presentation.animation;
  await expect.poll(clip).toMatchObject({ playing: false, time_ms: 20600 });
  await page.touchscreen.tap(57, 36);
  await expect.poll(async () => (await clip()).time_ms).toBeGreaterThan(20600);
  await page.setViewportSize(landscape);
  await checkStage(page, landscape);
  const position = (await clip()).time_ms;
  await expect.poll(async () => (await clip()).time_ms).toBeGreaterThan(position);
  await page.touchscreen.tap(110, 36);
  await expect.poll(async () => (await clip()).playing).toBe(false);
});

for (const [boardType, url, helpX] of [
  ["local", "/", 117],
  ["demo", "/?demo=1#demo/kanban/iris", 148],
]) {
  test("Help opens the tutorial on a narrow " + boardType + " board", async ({ page }) => {
    await page.setViewportSize({ width: 320, height: 640 });
    await open(page, url);
    const board = await read(page);
    await page.touchscreen.tap(helpX, 36);
    await expect.poll(async () => (await read(page)).panel).toBe("Help");
    await waitForFrame(page);
    await page.touchscreen.tap(190, 145);
    await expect(page).toHaveURL(/#demo\/tutorial$/);
    await waitForFrame(page);
    await page.touchscreen.tap(292, 28);
    await expect(page).not.toHaveURL(/#demo\/tutorial/);
    const restored = await read(page);
    expect(restored.panel).toBeNull();
    expect(restored.elements).toEqual(board.elements);
  });
}

test("the Help glow respects motion preferences and the page deadline", async ({ page }) => {
  await page.clock.install();
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await open(page, "/");
  await read(page);
  // Read just outside the question mark, clear of the icon and the bar's edge.
  const glowing = () => page.evaluate(async () => {
    const {base64} = await window.e6paint.command({op: "screenshot", scope: "editor"});
    const bytes = Uint8Array.from(atob(base64), c => c.charCodeAt(0));
    const image = await createImageBitmap(new Blob([bytes], {type: "image/png"}));
    const ctx = new OffscreenCanvas(1, 1).getContext("2d");
    ctx.drawImage(image, 171 * devicePixelRatio, 36 * devicePixelRatio, 1, 1, 0, 0, 1, 1);
    image.close();
    const [red, , blue] = ctx.getImageData(0,0,1,1).data;
    return blue - red > 4;
  });
  await expect.poll(glowing).toBe(true);
  await page.emulateMedia({ reducedMotion: "reduce" });
  await expect.poll(glowing).toBe(false);
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await expect.poll(glowing).toBe(true);
  await command(page, {op: "settings", reduced_motion: true});
  await expect.poll(glowing).toBe(false);
  await command(page, {op: "settings", reduced_motion: false});
  await expect.poll(glowing).toBe(true);
  await page.clock.fastForward(31000);
  await expect.poll(glowing).toBe(false);
  await page.setViewportSize(landscape);
  await waitForFrame(page);
  await page.setViewportSize(portrait);
  await waitForFrame(page);
  await expect.poll(glowing).toBe(false);
});

test("rotate the phone with Help open and use both tool layouts", async ({page}) => {
  await open(page, "/");
  await read(page);
  const rotate = async size => {
    await page.setViewportSize(size);
    await expect.poll(async () => (await read(page)).view.viewport.width).toBe(size.width * 2);
    await waitForFrame(page);
  };
  await page.touchscreen.tap(157, 36);
  await expect.poll(async () => (await read(page)).panel).toBe("Help");
  await rotate(landscape);
  await expect.poll(async () => (await read(page)).panel).toBe("Help");
  await page.touchscreen.tap(280, 145);
  await expect(page).toHaveURL(/#demo\/tutorial$/);
  await waitForFrame(page);
  await page.touchscreen.tap(724, 28);
  await expect(page).not.toHaveURL(/#demo\/tutorial/);
  await waitForFrame(page);
  await page.touchscreen.tap(108, 325);
  await expect.poll(async () => (await read(page)).tool).toBe("Sticky");
  await rotate(portrait);
  expect((await read(page)).tool).toBe("Sticky");
  await page.touchscreen.tap(36, 319);
  await expect.poll(async () => (await read(page)).tool).toBe("Rect");
});

test("fly from the delta-v map to the Venus balloon and return through the portal", async ({ page }) => {
  await open(page, "/?demo=1#demo/planets/iris/slide/2/time/5000");
  const board = await read(page);
  expect(board.presentation.path).toHaveLength(24);
  expect(board.presentation.ultrazoom).toBe(true);
  await page.setViewportSize(landscape);
  await checkStage(page, landscape);
  const target = board.elements.find(e => e.text === "03 Venus");
  await command(page, { op: "activate_button", id: target.id });
  const state = async () => (await read(page)).presentation;
  await expect.poll(state).toMatchObject({ index: 4, animation: { duration_ms: 110000 } });
  const toolbar = action => command(page, { op: "toolbar", command: action });
  await toolbar({ Animation: { time_ms: 103000, playing: false } });
  await expect.poll(async () => (await state()).animation?.cue).toBe("Ascent");
  await checkStage(page, landscape);
  await toolbar({ Animation: { time_ms: 88000, playing: false } });
  await expect(page).toHaveURL(/#demo\/planets\/iris\/slide\/5\/time\/88000$/);
  await page.reload();
  await page.waitForFunction(() => window.e6paint?.command);
  await expect.poll(state).toMatchObject({ animation: { playing: false, cue: "Lift budget" } });
  await page.setViewportSize(portrait);
  await checkStage(page, portrait);
  for (const [time_ms, cue] of [[30000, "Mountains"], [94500, "Sunset"], [103000, "Ascent"]]) {
    await toolbar({ Animation: { time_ms, playing: false } });
    await expect.poll(async () => (await state()).animation?.cue).toBe(cue);
    await checkStage(page, portrait);
  }
  await toolbar({ BeginPresentation: 23 });
  await command(page, { op: "navigate", direction: "next" });
  await expect.poll(state).toMatchObject({ index: 0, laps: 1 });
  await expect.poll(async () => (await state()).animation?.cue).toBe("The mission");
});
