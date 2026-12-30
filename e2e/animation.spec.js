const { test, expect } = require("@playwright/test");
const { collector, waitPainted, waitForFrame, modKey, pixel } = require("./helpers");

test.use({
  viewport: { width: 1360, height: 840 },
  launchOptions: {
    headless: process.env.E6PAINT_RELEASE_E2E === "1",
    args: [
      "--force-device-scale-factor=1",
      ...(process.env.E6PAINT_RELEASE_E2E === "1"
        ? ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"]
        : []),
    ],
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
  // The app drains commands at the start of its UI pass. A browser animation
  // frame alone doesn't guarantee egui has registered newly visible buttons.
  await read(page);
  await waitForFrame(page);
  // A slow software-rendered frame can outlast egui's click threshold.
  await page.mouse.click(x, y, { delay: 50 });
  await read(page);
  await waitForFrame(page);
}

test("edit the sun on the stage, then save an expression without expanding it", async ({ page }) => {
  await open(page);
  await send(page, { op: "settings", reduced_motion: true });
  const { frames } = await send(page, { op: "insert_template", template: "Cutscene" });
  const source = async () => (await read(page)).elements.find(e => e.id === frames[0]).script;
  const original = await source();
  await waitForFrame(page);
  await click(page, 957, 92);
  await waitForFrame(page);
  await click(page, 958, 590); // Sun at 3.8 s
  await click(page, 539, 314);
  await click(page, 1101, 666);
  await expect.poll(source).not.toBe(original);
  const moved = await source();
  const track = moved.split("object ")[1];
  expect(Math.abs(Number(track.match(/at 3800 1 0 (\S+)/)[1]))).toBeGreaterThan(0.1);
  await click(page, 957, 92);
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

test("scrub a shader draft, edit its formula and play it on the slide", async ({ page }) => {
  await open(page);
  await send(page, { op: "settings", reduced_motion: true });
  const { frames: [id] } = await send(page, { op: "insert_template", template: "ShaderLab" });
  const source = async () => (await send(page, { op: "get_script", id })).script;
  const original = await source();
  await waitForFrame(page);
  await click(page, 957, 92); // Edit shader opens Code directly
  const surface = () => page.screenshot({ clip: { x: 1020, y: 270, width: 100, height: 110 } });
  const first = await surface();
  await click(page, 986, 245);
  await expect.poll(async () => !(await surface()).equals(first)).toBe(true);
  const silk = await surface();
  await click(page, 457, 209); // + Shader
  await click(page, 553, 304); // Eclipse on the same panel
  await expect.poll(async () => !(await surface()).equals(silk)).toBe(true);
  await click(page, 319, 350);
  await page.keyboard.press(modKey + "+a");
  const script = original.replace(/float x = p.x;[\s\S]*?\nend/, "return vec3(progress, uv.x, uv.y);\nend");
  expect(script).not.toBe(original);
  await page.keyboard.type(script);
  await waitForFrame(page);
  expect(await source()).toBe(original);
  await click(page, 1101, 696);
  await expect.poll(source).toBe(script);
  await toolbar(page, "Present");
  await seek(page, 4000);
  expect((await read(page)).presentation.animation).toMatchObject({ cue: "Silk", time_ms: 4000 });
});

test("open the running shader source, rehearse a change and return to the editable slide", async ({ page }) => {
  await page.addInitScript(() => {
    Clipboard.prototype.writeText = async text => { window.copiedSource = text; };
  });
  await open(page);
  await send(page, { op: "settings", reduced_motion: true });
  const { frames: [id] } = await send(page, { op: "insert_template", template: "ShaderLab", present: true });
  const source = async () => (await send(page, { op: "get_script", id })).script;
  const original = await source();
  await seek(page, 4000);
  await waitForFrame(page);
  const surface = () => page.screenshot({ clip: { x: 1020, y: 270, width: 100, height: 110 } });
  const first = await surface();
  await click(page, 970, 36); // Shader code
  await click(page, 320, 276);
  await page.keyboard.press(modKey + "+a");
  await page.keyboard.press(modKey + "+c");
  await expect.poll(() => page.evaluate(() => window.copiedSource)).toBe(original);
  const edited = original
    .replace("words=Silk", "words=Silk variation")
    .replace("return vec3(red, green, blue);", "return vec3(1.0, 0.0, 1.0);");
  await page.keyboard.type(edited);
  await click(page, 265, 725); // Run code
  await expect.poll(async () => (await read(page)).presentation.animation).toMatchObject({
    cue: "Silk variation", time_ms: 4000, playing: false,
  });
  await click(page, 1126, 116); // Done
  await expect.poll(async () => !(await surface()).equals(first)).toBe(true);
  await click(page, 1300, 36); // Edit slide
  await expect.poll(async () => (await read(page)).selection).toEqual([id]);
  expect((await read(page)).presentation.index).toBeNull();
  expect(await source()).toBe(original);
});

test("save a shader variation from playback and reopen the demo copy", async ({ page }) => {
  await open(page, "/?demo=1#demo/shader-lab/iris/slide/1/time/4000");
  const { frame: id } = (await read(page)).presentation.animation;
  const source = async () => (await send(page, { op: "get_script", id })).script;
  const original = await source();
  const draft = original.replace("words=Silk", "words=Violet Silk")
    .replace("return vec3(red, green, blue);", "return vec3(1.0, 0.0, 1.0);");
  expect(draft).not.toBe(original);
  await click(page, 970, 36); // Shader code
  await click(page, 320, 276);
  await page.keyboard.press(modKey + "+a");
  await page.keyboard.type(draft);
  await waitForFrame(page);
  await click(page, 265, 725); // Run code
  await expect.poll(async () => (await read(page)).presentation.animation?.cue).toBe("Violet Silk");
  expect(await source()).toBe(original);

  await click(page, 366, 725); // Edit saved code
  await expect.poll(async () => (await read(page)).authoring.animation_editor?.source)
    .toContain("return vec3(1.0, 0.0, 1.0);");
  const editorSource = (await read(page)).authoring.animation_editor.source;
  const compiled = async source => (await send(page, { op: "check_script", id, source })).source;
  expect(await compiled(editorSource)).toBe(await compiled(draft));
  await expect(page).toHaveURL(/[?&]draft=/);
  await click(page, 1101, 696); // Save animation
  await expect.poll(source).toContain("words=Violet Silk");
  await expect.poll(async () => (await read(page)).authoring.copy_saving).toBe(false);

  const reload = collector(page);
  await page.reload();
  await waitPainted(page, reload);
  await waitForFrame(page);
  await expect.poll(source).toContain("return vec3(1.0, 0.0, 1.0);");
  await toolbar(page, "Present");
  await expect.poll(async () => (await read(page)).presentation.animation?.cue).toBe("Violet Silk");

  await open(page, "/?demo=1#demo/shader-lab/iris/slide/1");
  await expect.poll(source).toBe(original);
});

test("save a demo opened from the board after an OPFS write failure", async ({ page }) => {
  await page.addInitScript(() => {
    const { createWritable } = FileSystemFileHandle.prototype;
    window.failDemoCopySave = true;
    FileSystemFileHandle.prototype.createWritable = function (...args) {
      if (window.failDemoCopySave && this.name.startsWith("draft-")) {
        return Promise.reject(new Error("Test copy write failed"));
      }
      return createWritable.apply(this, args);
    };
  });

  await open(page);
  await send(page, { op: "settings", reduced_motion: true });
  const { frames: [id] } = await send(page, { op: "insert_template", template: "ShaderLab" });
  await click(page, 957, 92); // Edit shader directly from the board
  await expect.poll(async () => (await read(page)).authoring.animation_editor?.id).toBe(id);
  await expect(page).toHaveURL(/[?&]draft=/);
  await expect.poll(async () => (await read(page)).authoring.copy_save_error)
    .toContain("Test copy write failed");

  const { script } = await send(page, { op: "get_script", id });
  await send(page, { op: "set_script", id, source: script.replace("words=Silk", "words=Saved copy") });
  await expect.poll(async () => (await read(page)).authoring.copy_saving).toBe(false);
  await page.evaluate(() => { window.failDemoCopySave = false; });
  await send(page, { op: "keep_demo_copy" });
  await expect.poll(async () => (await read(page)).authoring).toMatchObject({
    copy_saving: false, copy_save_error: null,
  });

  const reload = collector(page);
  await page.reload();
  await waitPainted(page, reload);
  await waitForFrame(page);
  expect((await send(page, { op: "get_script", id })).script).toContain("words=Saved copy");
});

test("the playback code preview projects shader paint with the live camera shear", async ({ page }) => {
  await open(page);
  await page.keyboard.press("Escape");
  await send(page, { op: "settings", reduced_motion: true });
  const { slide } = await send(page, { op: "deck", action: { kind: "create", origin: { x: 0, y: 0 } } });
  const panel = async y => (await send(page, {
    op: "create", kind: "Rect", fill: 0xff29384c,
    bounds: { min: { x: 450, y }, max: { x: 530, y: y + 60 } },
  })).id;
  const red = await panel(100);
  const green = await panel(330);
  await send(page, {
    op: "set_script", id: slide,
    source: [
      `frame ${slide}`, "camera", "at ms=0 shear=0.6",
      `shader ${red} 0 1000`, "return vec3(1,0,0);", "end",
      `shader ${green} 0 1000`, "return vec3(0,1,0);", "end",
    ].join("\n"),
  });
  await toolbar(page, "Present");
  await toolbar(page, "ShowSlideCode");
  // The modal keeps the shader colors at full brightness above the dimmed slide.
  const separation = async () => {
    const png = await page.screenshot({ clip: { x: 760, y: 80, width: 410, height: 350 } });
    return page.evaluate(async data => {
      const bitmap = await createImageBitmap(await (await fetch(`data:image/png;base64,${data}`)).blob());
      const ctx = new OffscreenCanvas(bitmap.width, bitmap.height).getContext("2d");
      ctx.drawImage(bitmap, 0, 0);
      const pixels = ctx.getImageData(0, 0, bitmap.width, bitmap.height).data;
      const count = [0, 0];
      const sum = [0, 0];
      for (let i = 0; i < pixels.length; i += 4) {
        const [r, g, b] = [pixels[i], pixels[i + 1], pixels[i + 2]];
        const channel = r > 245 && g < 10 && b < 10 ? 0 : g > 245 && r < 10 && b < 10 ? 1 : -1;
        if (channel >= 0) {
          count[channel]++;
          sum[channel] += (i / 4) % bitmap.width;
        }
      }
      return count.every(n => n > 20) ? sum[1] / count[1] - sum[0] / count[0] : null;
    }, png.toString("base64"));
  };
  await expect.poll(separation).toBeGreaterThan(20);
});

test("a timed shader follows a shape after its form changes", async ({ page }) => {
  await open(page);
  await page.keyboard.press("Escape");
  await send(page, { op: "settings", reduced_motion: true });
  const { slide } = await send(page, { op: "deck", action: { kind: "create", origin: { x: 0, y: 0 } } });
  const { id } = await send(page, {
    op: "create", kind: "Rect", fill: 0xff29384c,
    bounds: { min: { x: 100, y: 100 }, max: { x: 400, y: 320 } },
  });
  await send(page, {
    op: "set_script", id: slide,
    source: `frame ${slide}\nshader ${id} 0 1000\nreturn vec3(1,0,0);\nend`,
  });
  await send(page, { op: "set_script", id, source: `frame ${slide}\ncaption 0 Activated` });
  const hit = (x, y) => send(page, { op: "hit_test", at: { x, y } });
  expect((await hit(110, 110)).id).toBe(id);

  await send(page, { op: "style", id, form: "Triangle" });
  await toolbar(page, "Present");
  await seek(page, 500);
  expect((await read(page)).presentation.animation).toMatchObject({ frame: slide, time_ms: 500 });
  const corner = await hit(110, 110);
  const inside = await hit(250, 220);
  expect(corner.id).not.toBe(id);
  expect(inside.id).toBe(id);
  await click(page, corner.screen.x, corner.screen.y);
  expect((await read(page)).presentation.animation.caption).toBeNull();
  await click(page, inside.screen.x, inside.screen.y);
  await expect.poll(async () => (await read(page)).presentation.animation.caption).toBe("Activated");
});

test("combine shapes on a blank slide and run the compound fill's actual source", async ({ page }) => {
  await page.addInitScript(() => {
    Clipboard.prototype.writeText = async text => { window.copiedSource = text; };
  });
  await open(page);
  await page.keyboard.press("Escape"); // Start from the blank demo board.
  await send(page, { op: "settings", reduced_motion: true });
  const { slide } = await send(page, { op: "deck", action: { kind: "create", origin: { x: 0, y: 0 } } });
  const { id: a } = await send(page, {
    op: "create", kind: "Rect", fill: 0xff79debc,
    bounds: { min: { x: 150, y: 100 }, max: { x: 550, y: 410 } },
  });
  const { id: b } = await send(page, {
    op: "create", kind: "Ellipse", fill: 0xffea972f,
    bounds: { min: { x: 350, y: 148 }, max: { x: 610, y: 408 } },
  });
  await send(page, {
    op: "style", id: a, fill_style: "Shade",
    stroke: { color: 0xff29384c, width: 4 }, pattern: "Dashed",
  });
  await send(page, { op: "select", ids: [a, b] });
  await expect.poll(async () => (await read(page)).selection).toEqual([a, b]);
  // The selection can be current while the browser still shows the gallery.
  // Wait for the active Merge tile, the XOR glyph and the selected Layers tile.
  const active = [83, 70, 215, 255];
  await expect.poll(() => pixel(page, 438, 91)).toEqual(active);
  await click(page, 451, 91); // Combine
  await expect.poll(() => pixel(page, 599, 129)).toEqual([35, 37, 58, 255]);
  await click(page, 662, 135); // Keep editable layers
  await expect.poll(() => pixel(page, 649, 135)).toEqual(active);
  await click(page, 605, 135); // Exclude (XOR)
  await expect.poll(async () => (await read(page)).elements.some(e => e.appearance?.compound))
    .toBe(true);
  const { selection: [id] } = await read(page);
  const appearance = async () => (await read(page)).elements.find(e => e.id === id).appearance;
  const saved = await appearance();
  expect(saved.compound.operation).toBe("exclude");
  expect(saved.compound.operands.map(operand => operand.form)).toEqual(["Rectangle", "Ellipse"]);
  expect(saved.compound.operands[0]).toMatchObject({
    fill_style: "Shade", outline: { color: 0xff29384c, pattern: "Dashed" },
  });
  const hit = async (x, y) => (await send(page, { op: "hit_test", at: { x, y } })).id;
  expect(await hit(200, 200)).toBe(id);
  expect(await hit(475, 270)).not.toBe(id);
  expect(await hit(580, 270)).toBe(id);

  const layer = (name, source) => ({
    name, source, blend: "replace", opacity: 1, enabled: true, start_ms: 0, end_ms: 5000,
  });
  const source = "return vec4(input.r, input.b, 0.0, input.a);";
  saved.compound.operands[0].appearance.layers.push(layer("Red", "return vec3(1.0, 0.0, 0.0);"));
  saved.compound.operands[1].appearance.layers.push(layer("Blue", "return vec3(0.0, 0.0, 1.0);"));
  saved.layers.push(layer("Tint", source));
  await send(page, { op: "set_appearance", id, appearance: saved });
  const { svg } = await send(page, { op: "export", format: "svg" });
  const fill = svg.match(/data:image\/png;base64,[A-Za-z0-9+/=]+/)[0];
  const pixels = await page.evaluate(async url => {
    const bitmap = await createImageBitmap(await (await fetch(url)).blob());
    const canvas = new OffscreenCanvas(bitmap.width, bitmap.height);
    const ctx = canvas.getContext("2d");
    ctx.drawImage(bitmap, 0, 0);
    return [0.1, 0.7, 0.95].map(x =>
      [...ctx.getImageData(x * bitmap.width, 0.55 * bitmap.height, 1, 1).data]
    );
  }, fill);
  expect(pixels).toEqual([[255, 0, 0, 255], [0, 0, 0, 0], [0, 255, 0, 255]]);

  await toolbar(page, "Present");
  expect((await read(page)).presentation.animation.time_ms).toBe(0);
  await seek(page, 1000);
  await waitForFrame(page);
  const slideColor = async () => {
    const { screen } = await send(page, { op: "hit_test", at: { x: 220, y: 200 } });
    return pixel(page, Math.round(screen.x), Math.round(screen.y));
  };
  const red = [255, 0, 0, 255];
  const blue = [0, 0, 255, 255];
  const savedVariation = "return vec4(0.0, 0.0, 1.0, input.a);";
  const editSource = async () => {
    await click(page, 330, 612);
    await page.keyboard.press(modKey + "+a");
    await waitForFrame(page);
    await page.keyboard.insertText(savedVariation);
    await expect.poll(() => pixel(page, 900, 300), { timeout: 15000 }).toEqual(blue);
  };
  await expect.poll(slideColor).toEqual(red);
  await click(page, 60, 35); // Fill shaders
  await click(page, 330, 612);
  await page.keyboard.press(modKey + "+a");
  await page.keyboard.press(modKey + "+c");
  await expect.poll(() => page.evaluate(() => window.copiedSource)).toBe(source);
  await editSource();
  await click(page, 298, 755); // Run code
  await expect.poll(async () =>
    (await send(page, { op: "get_appearance", id })).rehearsal?.layers[0].source
  ).toBe(savedVariation);
  await click(page, 1075, 85); // Done
  await expect.poll(slideColor).toEqual(blue);
  expect(await appearance()).toEqual(saved);
  await toolbar(page, "ExitPresentation");
  await toolbar(page, "Undo");
  expect((await appearance()).layers).toEqual([]);
  await toolbar(page, "Redo");
  expect(await appearance()).toEqual(saved);
  await toolbar(page, "Present");
  await seek(page, 1000);
  await expect.poll(slideColor).toEqual(red);

  await toolbar(page, "ExitPresentation");
  const script = [
    `frame ${slide}`, "camera", "at ms=0", "at ms=1000 turn=20",
    `shader id=${id} start=0 end=1000`, "return vec3(0.0, 0.0, 1.0);", "end",
  ].join("\n");
  await send(page, { op: "set_script", id: slide, source: script });
  await toolbar(page, "Present");
  await seek(page, 4000);
  const { presentation } = await read(page);
  expect(presentation.animation).toMatchObject({ duration_ms: 5000, time_ms: 4000 });
  expect(presentation.rotation).toBeCloseTo(20);
  await click(page, 60, 35); // The tint reads blue from the slide shader at the paused playhead.
  await expect.poll(() => pixel(page, 900, 300)).toEqual([0, 255, 0, 255]);

  await toolbar(page, "ExitPresentation");
  await send(page, { op: "set_script", id: slide, source: "" });
  await send(page, {
    op: "set_button", id: slide, steps: [{
      target: slide, zoom: 1, rotation: 27, translation: { x: 0, y: 0 },
      duration_ms: 0, shear: 0.1,
    }],
  });
  await toolbar(page, "Present");
  await seek(page, 4000);
  expect((await read(page)).presentation.rotation).toBeCloseTo(27);
  expect((await read(page)).presentation.shear).toBeCloseTo(0.1);

  await click(page, 60, 35); // Fill shaders
  await editSource();
  await click(page, 403, 755); // Edit saved fill
  await expect.poll(async () => (await read(page)).presentation.index).toBeNull();
  await expect.poll(async () => (await read(page)).authoring.fill_editor).toBe(id);
  expect(await appearance()).toEqual(saved);
  await click(page, 296, 746); // Save fill
  await expect.poll(async () => (await appearance()).layers[0].source).toBe(savedVariation);
});

test("compound masks clip operand shader evaluation and preserve authored styles", async ({ page }) => {
  await open(page);
  await page.keyboard.press("Escape");
  await send(page, { op: "settings", reduced_motion: true });
  const create = async (x, width) => {
    const { id } = await send(page, {
      op: "create", kind: "Rect", fill: 0xff29384c,
      bounds: { min: { x, y: 120 }, max: { x: x + width, y: 240 } },
    });
    return id;
  };
  const paint = await create(120, 240);
  const cut = await create(240, 120);
  await send(page, { op: "style", id: paint, fill_style: "Crosshatch", label_color: 0xffffffff });
  await send(page, { op: "select", ids: [paint, cut] });
  const { selection: [id] } = await toolbar(page, { CombineShapes: "subtract" });
  const shape = async () => (await read(page)).elements.find(e => e.id === id);
  const original = await shape();
  const appearance = original.appearance;
  const operand = appearance.compound.operands[0];
  expect.soft(operand).toMatchObject({ fill_style: "Crosshatch", hatch_light: true });
  operand.appearance.layers.push({
    name: "Left hemisphere", source: "return vec3(1.0, sqrt(0.5 - uv.x), 0.0);",
    blend: "replace", opacity: 1, enabled: true, start_ms: 0, end_ms: 2000,
  });
  await send(page, { op: "set_appearance", id, appearance });
  expect((await shape()).appearance).toEqual(appearance);
  const { svg } = await send(page, { op: "export", format: "svg" });
  expect(svg).toContain("data:image/png;base64,");
  await expect(send(page, { op: "style", id, form: "Ellipse", fill: 0xff0000ff }))
    .rejects.toThrow("Edit the operand forms");
  expect((await shape()).fill).toBe(original.fill);
  const { id: hit } = await send(page, { op: "hit_test", at: { x: 290, y: 180 } });
  expect(hit).not.toBe(id);
});

test("compound connections follow the cut, survive duplication, and track shaded movement", async ({ page }) => {
  await open(page);
  await page.keyboard.press("Escape");
  await send(page, { op: "settings", reduced_motion: true });
  const { slide } = await send(page, { op: "deck", action: { kind: "create", origin: { x: 0, y: 0 } } });
  const create = async x => {
    const { id } = await send(page, {
      op: "create", kind: "Rect", fill: 0xff29384c,
      bounds: { min: { x, y: 100 }, max: { x: x + 100, y: 220 } },
    });
    return id;
  };
  const a = await create(100);
  const b = await create(260);
  const target = await create(520);
  await send(page, { op: "select", ids: [a, b] });
  const { selection: [id] } = await toolbar(page, { CombineShapes: "subtract" });
  const start = { id, side: "East" };
  const end = { id: target, side: "West" };
  const { id: wire } = await send(page, { op: "connect", start, end });
  const element = async id => (await read(page)).elements.find(e => e.id === id);
  const origin = async () => (await element(wire)).points[0];
  const appearance = (await element(id)).appearance;
  const save = () => send(page, { op: "set_appearance", id, appearance });
  expect.soft((await origin()).x).toBeCloseTo(200);

  appearance.compound.operation = "intersect";
  await save();
  await expect(send(page, { op: "connect", start, end })).rejects.toThrow("no geometry");
  expect((await element(wire)).link_pending).toBe(true);
  expect((await element(wire)).diagram.anchors[0]).toEqual(start);
  await toolbar(page, "Undo");
  expect((await element(wire)).link_pending).toBe(false);
  expect((await origin()).x).toBeCloseTo(200);

  appearance.compound.operation = "subtract";
  await send(page, { op: "label", id, text: "Cut shape" });
  await send(page, { op: "style", id, font_size: 20 });
  appearance.compound.operands[0].transform.origin.x = -0.25;
  await save();
  expect((await element(id)).font_size).toBe(20);
  expect((await origin()).x).toBeCloseTo(135);

  await send(page, { op: "select", ids: [id, wire, target] });
  const { selection: copies } = await toolbar(page, "Duplicate");
  const clones = (await read(page)).elements.filter(e => copies.includes(e.id));
  const clonedShape = clones.find(e => e.appearance?.compound);
  const clonedWire = clones.find(e => e.kind === "Connector");
  expect(clonedWire.diagram.anchors[0].id).toBe(clonedShape.id);
  expect(clonedWire.points[0].x).toBeCloseTo(159);
  await toolbar(page, "Undo");

  await send(page, { op: "label", id, text: "" });
  await send(page, {
    op: "set_script", id: slide,
    source: [
      `frame ${slide}`, `object ${id}`, "at ms=0", "at ms=1000 x=0.1 y=0.2",
      `shader id=${id} start=0 end=1000`, "return vec3(uv.x, uv.y, 0.5);", "end",
    ].join("\n"),
  });
  await toolbar(page, "Present");
  await seek(page, 1000);
  const hit = await send(page, { op: "hit_test", at: { x: 377.5, y: 216.25 } });
  expect(hit.id).toBe(wire);
});

test("zoom-loop copies follow the source geometry and overlapping decks keep separate clocks", async ({ page }) => {
  await open(page);
  await page.keyboard.press("Escape");
  await send(page, { op: "settings", reduced_motion: true });
  const deck = action => send(page, { op: "deck", action });
  const { slide } = await deck({ kind: "create", origin: { x: 0, y: 0 } });
  await deck({ kind: "add", slide, placement: "inside", origin: { x: 540, y: 240 } });
  await deck({ kind: "infinite", slide, enabled: true });
  const rect = async (x, y, width, height) => {
    const { id } = await send(page, {
      op: "create", kind: "Rect", fill: 0xff29384c,
      bounds: { min: { x, y }, max: { x: x + width, y: y + height } },
    });
    return id;
  };
  const a = await rect(100, 100, 70, 100);
  const b = await rect(150, 120, 50, 60);
  await send(page, { op: "select", ids: [a, b] });
  const { selection: [compound] } = await toolbar(page, { CombineShapes: "union" });
  const appearance = (await read(page)).elements.find(e => e.id === compound).appearance;
  const fill = end_ms => ({
    name: "Highlight", source: "return vec3(uv.x, progress, 1.0);",
    blend: "replace", opacity: 1, enabled: true, start_ms: 0, end_ms,
  });
  appearance.layers.push(fill(2000));
  await send(page, { op: "set_appearance", id: compound, appearance });
  await send(page, {
    op: "set_script", id: slide,
    source: `frame ${slide}\nobject ${compound}\nat ms=0\nat ms=1000 x=0.2`,
  });
  const { slide: foreignSlide } = await deck({ kind: "create", origin: { x: 800, y: 0 } });
  const foreignShape = await rect(870, 100, 50, 50);
  await send(page, { op: "set_appearance", id: foreignShape, appearance: { layers: [fill(6000)] } });
  expect((await read(page)).elements.find(e => e.id === foreignShape).frame).toBe(`el_${foreignSlide}`);

  await toolbar(page, { BeginPresentation: 0 });
  await seek(page, 1000);
  expect.soft((await read(page)).presentation.animation.duration_ms).toBe(2000);
  const hit = async (x, y) => (await send(page, { op: "hit_test", at: { x, y } })).id;
  expect.soft(await hit(340, 150)).toBe(compound);
  expect.soft(await hit(772 + 340 * 0.144, 312 + 150 * 0.144)).toBe(compound);
  expect(await hit(140, 150)).not.toBe(compound);
  await toolbar(page, { EditFill: compound });
  await send(page, { op: "navigate", direction: "next" });
  expect((await read(page)).presentation.index).toBe(1);
  await waitForFrame(page);
  await page.keyboard.press("ArrowLeft");
  await expect.poll(async () => (await read(page)).presentation.index).toBe(0);
});

test("viewport capture samples visible fills when an offscreen shader fails", async ({ page }) => {
  const log = collector(page);
  await open(page);
  await page.keyboard.press("Escape");
  await send(page, { op: "settings", reduced_motion: true });
  const { slide } = await send(page, { op: "deck", action: { kind: "create", origin: { x: 0, y: 0 } } });
  const { id } = await send(page, {
    op: "create", kind: "Rect", fill: 0xff29384c,
    bounds: { min: { x: 870, y: 100 }, max: { x: 960, y: 190 } },
  });
  await send(page, { op: "set_appearance", id, appearance: { layers: [{
    name: "Bad sample", source: "return vec3(sqrt(progress - 0.1), 0.0, 0.0);",
    blend: "replace", opacity: 1, enabled: true, start_ms: 1000, end_ms: 2000,
  }] } });
  await send(page, {
    op: "set_script", id: slide,
    source: `frame ${slide}\ncamera\nat ms=0 scale=3 x=-0.3\nat ms=1000 scale=3 x=-0.3\nat ms=1040\nlocator 0 on`,
  });
  await toolbar(page, "Present");
  await seek(page, 1000);
  const capture = () => send(page, { op: "screenshot", scope: "viewport" });
  expect((await read(page)).presentation.animation.locator).toBe(true);
  expect((await capture()).base64).toMatch(/^iVBORw0KGgo/);
  await expect.poll(async () => {
    const png = await page.screenshot({ clip: { x: 1090, y: 20, width: 250, height: 130 } });
    return page.evaluate(async data => {
      const bitmap = await createImageBitmap(await (await fetch(`data:image/png;base64,${data}`)).blob());
      const ctx = new OffscreenCanvas(bitmap.width, bitmap.height).getContext("2d");
      ctx.drawImage(bitmap, 0, 0);
      const pixels = ctx.getImageData(0, 0, bitmap.width, bitmap.height).data;
      let red = 0;
      for (let i = 0; i < pixels.length; i += 4) {
        if (pixels[i] > 100 && pixels[i] - Math.max(pixels[i + 1], pixels[i + 2]) > 65) red++;
      }
      return red;
    }, png.toString("base64"));
  }).toBeGreaterThan(20);
  expect(log.filter(line => line.includes("Bad sample"))).toEqual([]);
  await seek(page, 1040);
  // The error is also surfaced by capture when that part of the slide enters view.
  await expect(capture()).rejects.toThrow("Bad sample");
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

test("inspect and share a paused camera without losing the object tracks", async ({ page, browser }) => {
  await open(page);
  await send(page, {op:"insert_template", template:"Cutscene", present:true});
  await seek(page, 800);
  await page.mouse.move(640, 380);
  await page.mouse.wheel(0, -120);
  await expect.poll(() => new URL(page.url()).hash).toContain("/time/800/at/");
  const paused = await read(page);
  expect(paused.presentation.animation).toMatchObject({playing:false, inspecting:true, time_ms:800});
  await page.keyboard.press("h");
  await expect.poll(async () => (await read(page)).presentation.controls_hidden).toBe(true);
  await click(page, 40, 100);
  await expect.poll(async () => (await read(page)).presentation.controls_hidden).toBe(false);
  const guest = await browser.newPage({viewport:{width:1360,height:840}});
  try {
    await open(guest, page.url());
    const copy = await read(guest);
    expect(copy.presentation.animation).toMatchObject({playing:false, inspecting:true, time_ms:800});
    expect(copy.view.zoom).toBeCloseTo(paused.view.zoom, 3);
    expect(copy.view.center.x).toBeCloseTo(paused.view.center.x, 2);
    await guest.keyboard.press("Space");
    await expect.poll(async () => (await read(guest)).presentation.animation.playing).toBe(true);
    await guest.keyboard.press("Space");
    await expect.poll(async () => (await read(guest)).presentation.animation.playing).toBe(false);
  } finally { await guest.close(); }
});

test("board find owns typing and cycles matches without editing the selected frame", async ({ page }) => {
  await open(page);
  await send(page, {op:"insert_template", template:"Kanban"});
  const original = (await read(page)).elements;
  await page.keyboard.press(modKey + "+f");
  await expect.poll(async () => (await read(page)).panel).toBe("Layers");
  await page.keyboard.type("help");
  await expect.poll(async () => (await read(page)).search).toBe("help");
  await page.keyboard.press("Enter");
  await expect.poll(async () => (await read(page)).selection).toEqual([original.find(e=>e.text==="Help center").id]);
  await page.keyboard.press(modKey + "+f");
  await waitForFrame(page);
  await page.keyboard.type("in");
  await expect.poll(async () => (await read(page)).search).toBe("in");
  const matches = (await send(page, {op:"search", query:"in"})).matches;
  expect(matches.length).toBeGreaterThan(1);
  for (const [key,index] of [["Enter",0],["Enter",1],["Shift+Enter",0]]) {
    await page.keyboard.press(key);
    await expect.poll(async () => (await read(page)).selection).toEqual([matches[index].id]);
  }
  await page.keyboard.press("Escape");
  await expect.poll(async () => (await read(page)).panel).toBeNull();
  expect((await read(page)).elements).toEqual(original);
});

test("filter the template gallery by keyboard and insert the result", async ({page}) => {
  await open(page);
  await page.keyboard.press(modKey + "+f");
  await waitForFrame(page);
  await page.keyboard.type("daily scrum");
  await expect.poll(async () => (await read(page)).template_search).toBe("daily scrum");
  await page.keyboard.press("Enter");
  await expect.poll(async () => (await read(page)).elements[0]?.text).toBe("Daily standup");
  expect((await read(page)).editing).toBeNull();
  await send(page,{op:"panel", tab:"Library"});
  await waitForFrame(page);
  await page.keyboard.press(modKey + "+f");
  await waitForFrame(page);
  await page.keyboard.type("cutscene");
  await expect.poll(async () => (await read(page)).template_search).toBe("cutscene");
  await page.keyboard.press("Shift+Enter");
  await expect.poll(async () => (await read(page)).presentation.animation?.duration_ms).toBe(5000);
});

test("seek by flight cue and reopen the same paused scene", async ({ page }) => {
  await open(page);
  await send(page, { op: "settings", reduced_motion: true });
  await send(page, { op: "insert_template", template: "LaunchSequence", present: true });
  const animation = async () => (await read(page)).presentation.animation;
  expect(await animation()).toMatchObject({ cue: "Crew access", time_ms: 0, playing: false });
  await waitForFrame(page);
  await click(page, 910, 36);
  await click(page, 915, 168);
  await expect.poll(animation).toMatchObject({ cue: "Upper stage", time_ms: 20600, playing: false });
  await expect.poll(() => new URL(page.url()).hash).toBe("#demo/launch-sequence/iris/slide/1/time/20600");
  await page.reload();
  await page.waitForFunction(() => window.e6paint?.command !== undefined);
  await expect.poll(animation).toMatchObject({ cue: "Upper stage", time_ms: 20600, playing: false });
  await seek(page, 88000);
  expect(await animation()).toMatchObject({ cue: "Shock diamonds", locator: true });
  await seek(page, 83600);
  expect((await animation()).locator).toBe(false);
  expect((await animation()).cue).toBe("Liftoff");
  await send(page, { op: "navigate", direction: "previous" });
  expect(await animation()).toMatchObject({ cue: "Ignition", time_ms: 77600 });
  for (let i = 0; i < 3; i++) {
    await send(page, { op: "navigate", direction: "next" });
    await waitForFrame(page);
  }
  await seek(page, 61000);
  await expect.poll(() => new URL(page.url()).hash).toBe("#demo/launch-sequence/iris/slide/4/time/61000");
  await page.reload();
  await page.waitForFunction(() => window.e6paint?.command !== undefined);
  await expect.poll(animation).toMatchObject({ cue: "Hard capture", time_ms: 61000, playing: false, locator: false });
  await send(page, { op: "navigate", direction: "previous" });
  expect(await animation()).toMatchObject({ cue: "Contact", time_ms: 49500, locator: true });
});

const practice = (page, kind, options = {}) =>
  send(page, {op: "tutorial", action: {kind, ...options}});

test("tutorial links restore a lesson, its gallery and individual guide pages", async ({page}) => {
  await open(page, "/#demo/lesson/23");
  const state = () => practice(page, "read");
  await expect.poll(state).toMatchObject({ open: true, lesson: 23, gallery: false });
  const lesson = await state();
  expect(lesson.elements).toHaveLength(2);
  expect(lesson.source).toBe(lesson.example);
  await practice(page, "category", { category: "shaders" });
  await expect(page).toHaveURL(/#demo\/tutorial\/shaders$/);
  await page.goBack();
  await expect.poll(state).toMatchObject({ gallery: false, lesson: 23, source: lesson.source });
  await page.goForward();
  await expect.poll(state).toMatchObject({ gallery: true });
  await practice(page, "home");
  await expect(page).toHaveURL(/#demo\/tutorial$/);
  for (const category of ["shapes", "agile"]) {
    await practice(page, "category", { category });
    await expect(page).toHaveURL(new RegExp("#demo/tutorial/" + category + "$"));
    await page.goBack();
    await expect.poll(state).toMatchObject({ open: true, category: null });
    await page.goForward();
    await expect.poll(state).toMatchObject({ open: true, category });
    await page.goBack();
    await expect.poll(state).toMatchObject({ open: true, category: null });
  }
  await practice(page, "tour");
  await expect(page).toHaveURL(/#tour\/drawing$/);
  await page.evaluate(() => { location.hash = "tour/ai"; });
  await waitForFrame(page);
  await page.keyboard.press("Escape");
  await expect(page).not.toHaveURL(/#tour\//);
});

test("animation tutorial starts blank, draws and moves a shape and checks a handwritten script", async ({page}) => {
  await open(page);
  await page.keyboard.press("Escape");
  await waitForFrame(page);
  const board = await read(page);
  // Escape can be queued while the gallery still covers the board toolbar.
  await expect.poll(() => pixel(page, 28, 180)).toEqual([83, 70, 215, 255]);
  await click(page, 410, 36); // Tutorial in the board toolbar
  await expect(page).toHaveURL(/#demo\/tutorial$/);
  await practice(page, "category", {category: "animations"});
  await expect(page).toHaveURL(/#demo\/lesson\/1$/);
  const start = await practice(page, "read");
  expect(start.lessons).toHaveLength(18);
  expect(start.elements).toEqual([]);
  expect(start.animation).toBeNull();
  expect(start.source).toBe("");
  await click(page, 400, 390);
  expect((await practice(page, "read")).elements).toHaveLength(1);
  const drag = async (x,y,x2,y2) => {
    await page.mouse.move(x, y);
    await waitForFrame(page);
    await page.mouse.down();
    await waitForFrame(page);
    await page.mouse.move(x2, y2, {steps: 10});
    await waitForFrame(page);
    await page.mouse.up();
    await waitForFrame(page);
  };
  await drag(330,410,470,545);
  const initial = await practice(page, "read");
  expect(initial.elements[1].name).toBe("Ellipse");
  await drag(400,465,500,425);
  const moved = await practice(page, "read");
  expect(moved.elements[1].bounds.min.x).toBeGreaterThan(initial.elements[1].bounds.min.x);
  await click(page,950,208);
  expect((await practice(page,"read")).building).toBe(false);
  expect((await practice(page,"read")).source).toBe("");
  await click(page,976,584);
  await page.keyboard.type("frame 1\nobject 2\nat 0 0 0 0 0");
  await waitForFrame(page);
  await page.keyboard.press(modKey + "+Enter");
  await expect.poll(async () => (await practice(page, "read")).error).toMatch(/Line 3/);
  await click(page,976,584);
  await page.keyboard.press(modKey + "+a");
  const source = "frame id=@frame1\nobject id=@circle1\nafter ms=1700 y=-0.3";
  await page.keyboard.type("frame id=@frame1\nobject id=@ci");
  await waitForFrame(page);
  await page.keyboard.press("Tab");
  await waitForFrame(page);
  await page.keyboard.type("\nafter ms=1700 y=-0.3");
  await expect.poll(async () => (await practice(page, "read")).source).toBe(source);
  await waitForFrame(page);
  await page.keyboard.press(modKey + "+Enter");
  await expect.poll(async () => (await practice(page, "read")).solved).toBe(true);
  await click(page, 1293, 27);
  await expect(page).toHaveURL(/#demo\/lesson\/2$/);
  expect((await practice(page, "read")).source).toBe("");
  await page.keyboard.press("ArrowLeft");
  await expect.poll(async () => (await practice(page, "read")).source).toBe(source);
  await page.keyboard.press("Escape");
  await expect.poll(async () => (await practice(page, "read")).open).toBe(false);
  expect((await read(page)).elements).toEqual(board.elements);
  expect((await read(page)).view).toEqual(board.view);
});

test("shader tutorial gallery lets a beginner preview, edit and resume a lesson", async ({page}) => {
  await open(page, "/#demo/tutorial/shaders");
  const state = () => practice(page, "read");
  await expect.poll(async () => (await state()).gallery).toBe(true);
  expect((await state()).lessons.map(l => l.lesson)).toEqual([19, 20, 21, 22, 23, 24]);
  await click(page, 330, 300); // Animate a color
  await expect.poll(state).toMatchObject({ gallery: false, solved: false });
  await expect(page).toHaveURL(/#demo\/lesson\/19$/);
  // Wait for the workshop's dark practice frame to replace the gallery.
  await expect.poll(() => pixel(page, 40, 220)).toEqual([37, 38, 83, 255]);
  const start = await state();
  expect(start.steps).toHaveLength(3);
  expect(start.animation.playing).toBe(false);
  expect(start.source).toBe(start.example);
  await click(page, 930, 421); // Insert edit
  await expect.poll(async () => (await state()).source).toContain(start.edit);
  expect((await state()).solved).toBeNull();
  await click(page, 941, 602); // Run shader
  await expect.poll(async () => (await state()).solved).toBe(true);
  const saved = await state();
  await click(page, 954, 706); // Next
  await expect(page).toHaveURL(/#demo\/lesson\/20$/);
  expect((await state()).title).toBe("Blend a sunset");
  await page.keyboard.press("ArrowLeft");
  await expect.poll(async () => (await state()).source).toBe(saved.source);
  expect((await state()).completed[18]).toBe(true);
  await click(page, 1112, 85); // All shaders
  await expect.poll(async () => (await state()).gallery).toBe(true);
  await expect(page).toHaveURL(/#demo\/tutorial\/shaders$/);
  await click(page, 982, 512); // Paint clouds
  await expect(page).toHaveURL(/#demo\/lesson\/24$/);
  expect((await state()).elements).toHaveLength(2);
});

test("phone shader tutorial keeps Run visible with reduced motion", async ({page}) => {
  await page.setViewportSize({width:360,height:720});
  await open(page, "/#demo/tutorial/shaders");
  await send(page, {op:"settings", reduced_motion:true});
  await click(page, 103, 259);
  await expect.poll(async () => (await practice(page, "read")).solved).toBe(false);
  await click(page, 58, 615); // Insert edit
  await click(page, 68, 695); // Run shader
  await expect.poll(async () => (await practice(page, "read")).solved).toBe(true);
  expect((await practice(page, "read")).animation.playing).toBe(false);
  await click(page, 285, 28);
  await expect(page).toHaveURL(/#demo\/lesson\/20$/);
});

test("shader tutorial runs the editable source on a shape drawn from scratch", async ({page}) => {
  await open(page, "/#demo/tutorial/shaders");
  await expect(page).toHaveURL(/#demo\/tutorial\/shaders$/);
  await practice(page, "frame", {fill: 0xff252653});
  await expect(page).toHaveURL(/#demo\/lesson\/19$/);
  const built = await practice(page, "draw", {shape: "rect", fill: 0xffecba42, x: 200, y: 120, width: 560, height: 300});
  const original = built.example;
  expect(original).toContain("shader id=");
  await practice(page, "run", {source: original});
  await practice(page, "seek", {time_ms: 1000});
  await waitForFrame(page);
  const clip = {x: 215, y: 260, width: 330, height: 210};
  const before = await page.screenshot({clip});
  const lines = original.split("\n");
  lines.splice(built.replace[0], built.replace[1] - built.replace[0], built.edit);
  const changed = lines.join("\n");
  const edited = await practice(page, "run", {source: changed});
  expect(edited.source).toBe(changed);
  expect(edited.solved).toBe(true);
  await practice(page, "seek", {time_ms: 1000});
  await waitForFrame(page);
  expect(await page.screenshot({clip})).not.toEqual(before);
});

test("tutorial previews the example and checks the learner's own edit", async ({page}) => {
  await open(page, "/#demo/lesson/1");
  await practice(page, "frame", {fill: 0xff252653});
  await practice(page, "draw", {shape: "ellipse", fill: 0xffffbd44, x: 360, y: 180, width: 190, height: 190});
  // The new reference button appears in the same frame as the orange circle.
  await expect.poll(() => pixel(page, 410, 410)).toEqual([255, 189, 68, 255]);
  await click(page, 1013, 397);
  await click(page, 1020, 452);
  await page.keyboard.press(modKey + "+a");
  await page.keyboard.type("sun");
  await waitForFrame(page);
  await page.keyboard.press("Enter");
  await expect.poll(async () => (await practice(page, "read")).elements[1].reference).toBe("@sun");
  const start = await practice(page, "write");
  expect(start.example).toContain("object id=@sun");
  await waitForFrame(page);
  expect(start.source).toBe("");
  expect(start.syntax).toContain("after ms=time [x=widths] [y=heights]");
  expect(start.location).toBe("Replace line 3");
  await click(page, 1285, 341);
  const preview = await practice(page, "read");
  expect(preview.source).toBe(start.example);
  expect(preview.solved).toBe(false);
  expect(preview.completed[0]).toBe(false);
  await click(page, 1170, 613);
  await page.keyboard.press(modKey + "+End");
  for (let n = 0; n < 5; n++) await page.keyboard.press("Backspace");
  await page.keyboard.type("y=-0.35");
  await waitForFrame(page);
  await page.keyboard.press(modKey + "+Enter");
  await expect.poll(async () => (await practice(page, "read")).solved).toBe(true);
  const result = await practice(page, "read");
  expect(result.source).toBe(start.example.replace("x=0.2", "y=-0.35"));
  expect(result.example).toBe(start.example);
  expect(result.completed[0]).toBe(true);
});

test("tutorial links start the requested lesson on a phone and allow reduced motion practice", async ({page}) => {
  await page.setViewportSize({width:390,height:740});
  await open(page, "/#demo/lesson/16");
  const lesson = await practice(page, "read");
  expect(lesson.lesson).toBe(16);
  expect(lesson.animation).toBeNull();
  expect(lesson.elements).toEqual([]);
  await send(page, {op:"settings",reduced_motion:true});
  await click(page, 318, 28);
  await expect(page).toHaveURL(/#demo\/lesson\/17$/);
  await page.setViewportSize({width:360,height:720});
  await waitForFrame(page);
  await click(page, 253, 28);
  await expect(page).toHaveURL(/#demo\/lesson\/16$/);
  await click(page, 289, 28);
  await expect(page).toHaveURL(/#demo\/lesson\/17$/);
  await click(page,180,132);
  await click(page,140,175);
  const first = await practice(page, "read");
  expect(first.elements).toHaveLength(2);
  expect(first.required).toMatch(/second frame/);
  await click(page,87,517);
  await click(page,180,142);
  const ready = await practice(page, "write");
  expect(ready.elements).toHaveLength(4);
  expect(ready.source).toBe("");
  expect(ready.syntax).toBe("next id=@frame");
  expect(ready.edit).toBe("next id=@frame2");
  const answer = await practice(page, "run", {source:ready.example+"\n"+ready.edit});
  expect(answer.animation.playing).toBe(false);
  expect(answer.animation.next).toBe(3);
  await practice(page, "seek", {time_ms:3500});
  await expect.poll(async () => (await practice(page, "read")).animation.cue).toBe("Horizon");
  expect((await practice(page, "follow")).frame).toBe(3);
  await click(page, 331, 28);
  await expect.poll(async () => (await practice(page, "read")).open).toBe(false);
});

test("tutorial drag at a paused time writes a reversible position key", async ({page}) => {
  await open(page, "/#demo/lesson/18");
  await practice(page, "frame", {fill: 0xff252653});
  await practice(page, "draw", {shape: "ellipse", fill: 0xffffbd44, x:390, y:180, width:180, height:180});
  const start = await practice(page, "write");
  await practice(page, "run", {source:start.example});
  await practice(page, "seek", {time_ms:1500});
  await waitForFrame(page);
  await page.mouse.move(538, 395);
  await page.mouse.down();
  await waitForFrame(page);
  await page.mouse.move(480, 295, {steps:10});
  await waitForFrame(page);
  await page.mouse.up();
  await expect.poll(async () => (await practice(page, "read")).solved).toBe(true);
  const end = await practice(page, "read");
  expect(end.elements).toEqual(start.elements);
  expect(end.animation.time_ms).toBe(1500);
  expect(end.animation.playing).toBe(false);
  expect(end.source).toContain("position id=@circle1 ms=1500 x=");
  expect(end.source).toMatch(/y=-0\.2/);
  expect((await practice(page, "undo_drag")).source).toBe(start.example);
});

test("convert a gradient from Fill style and save its editable shader", async ({ page }) => {
  await open(page);
  await send(page, { op: "panel", tab: null });
  const gradient = { from: 0xff2542ff, to: 0xff23ffff, direction: "diagonal" };
  const { id } = await send(page, { op: "create_shader", name: "Horizon", gradient });
  const layer = async () => (await send(page, { op: "work_area" })).shaders[0];
  await expect.poll(layer).toMatchObject({ id, gradient });
  // The model can be ready while the first shader frame still blocks pointer
  // release. Wait for the blue-to-cyan ramp to reach the compositor.
  await expect.poll(async () => {
    const [r, g, b, a] = await pixel(page, 680, 420);
    return r < 50 && g > 100 && g < 210 && b === 255 && a === 255;
  }, { message: "Horizon gradient visible at the center of the canvas" }).toBe(true);
  await click(page, 421, 90); // Fill style
  await click(page, 491, 270); // Gradients & shaders
  await expect.poll(async () => (await read(page)).authoring.fill_editor).toBe(id);
  await click(page, 330, 656); // Convert to shader
  await click(page, 290, 658); // Save fill
  await expect.poll(layer).toMatchObject({ id, gradient: null });
  const saved = (await read(page)).elements.find(e => e.id === id);
  expect(saved.appearance.layers[0].source).toContain("return vec4(");
  await toolbar(page, "Undo");
  await expect.poll(layer).toMatchObject({ id, gradient });
});
