const { test, expect } = require("@playwright/test");
const { collector, pixel, waitPainted, waitForFrame } = require("./helpers");

test.use({
  viewport: { width: 1360, height: 840 },
  launchOptions: {
    headless: false,
    args: ["--force-device-scale-factor=1"],
  },
});

const send = (page, request) => page.evaluate(cmd => window.e6paint.command(cmd), request);
const read = page => send(page, { op: "read" });
const scenes = page => send(page, { op: "scenes" });
async function open(page, url = "/?demo=1") {
  const log = collector(page);
  await page.goto(url);
  await waitPainted(page, log);
  await send(page, { op: "settings", reduced_motion: true });
  await waitForFrame(page);
}

async function click(page, x, y) {
  await page.mouse.move(x, y, { steps: 4 });
  await waitForFrame(page);
  await page.mouse.click(x, y, { delay: 75 });
  await waitForFrame(page);
}

test("find and play a trigger, return to its list and open the scene gallery", async ({ page }) => {
  await open(page);
  const { frames } = await send(page, { op: "insert_template", template: "OceanExplorer" });
  await click(page, 1094, 36);
  await expect.poll(async () => (await read(page)).panel).toBe("Scenes");
  const inventory = await scenes(page);
  expect(inventory).toMatchObject({ scenes: 3, triggers: 4, scripts: 0, issues: 0 });
  const returns = inventory.entries.filter(e => e.name === "Surface");
  expect(returns.map(e => e.source_frame)).toEqual(frames.slice(1));
  await click(page, 1110, 286);
  expect((await read(page)).selection).toEqual([inventory.entries[1].id]);
  await click(page, 1319, 287);
  await expect.poll(async () => (await read(page)).presentation.index).toBe(1);
  await page.keyboard.press("Escape");
  await expect.poll(async () => (await read(page)).presentation.index).toBeNull();
  expect((await read(page)).panel).toBe("Scenes");
  expect(await scenes(page)).toEqual(inventory);
  await click(page, 1237, 97);
  await expect(page).toHaveURL(/#demo\/gallery\/scenes\/iris/);
  await page.reload();
  await expect.poll(async () => page.evaluate(() => window.e6paint?.command !== undefined)).toBe(true);
  await expect.poll(async () => (await read(page)).panel).toBe("Library");
  await waitForFrame(page);
  await click(page, 654, 325);
  await expect.poll(async () => (await read(page)).presentation.index).toBe(0);
  expect((await scenes(page)).scripts).toBe(3);
  await expect.poll(async () => (await read(page)).view.transitioning).toBe(false);
  await page.mouse.move(283, 586);
  await expect(page.locator("#e6paint_canvas")).toHaveCSS("cursor", "pointer");
  await click(page, 283, 586);
  await expect.poll(async () => (await read(page)).presentation.animation?.duration_ms).toBe(1550);
});

test("filter scripts across decks and edit one directly from the page list", async ({ page }) => {
  await open(page);
  for (const template of ["Storyboard", "StageCues", "LaunchSequence"]) {
    await send(page, { op: "insert_template", template });
  }
  await click(page, 1094, 36);
  await click(page, 1280, 139);
  const inventory = await scenes(page);
  expect(inventory).toMatchObject({ scenes: 8, triggers: 10, scripts: 7, issues: 0 });
  await click(page, 1319, 234);
  await expect.poll(async () => (await read(page)).presentation.animation?.duration_ms).toBe(1550);
  await page.keyboard.press("Escape");
  await expect.poll(async () => (await read(page)).presentation.index).toBeNull();
  await click(page, 1285, 234);
  await click(page, 630, 588);
  await click(page, 558, 332);
  await click(page, 1100, 634);
  expect((await scenes(page)).entries.find(e => e.name === "Spin").keys).toBe(4);
  await click(page, 1100, 183);
  await page.keyboard.type("Bounce");
  await page.keyboard.press("Enter");
  const bounce = inventory.entries.find(e => e.name === "Bounce");
  await expect.poll(async () => (await read(page)).selection).toEqual([bounce.id]);
  expect((await read(page)).panel).toBe("Scenes");
  expect((await read(page)).editing).toBeNull();
  await page.setViewportSize({ width: 390, height: 770 });
  await waitForFrame(page);
  await expect.poll(async () => (await read(page)).view.viewport.width).toBe(390);
  await page.mouse.move(349, 234);
  await waitForFrame(page);
  await expect(page.locator("#e6paint_canvas")).toHaveCSS("cursor", "pointer");
  await click(page, 349, 234);
  await expect.poll(async () => (await read(page)).presentation.animation?.duration_ms).toBe(1300);
});

test("turn an existing object into a button and undo without closing the list", async ({ page }) => {
  await open(page);
  const { frames } = await send(page, { op: "insert_template", template: "StageCues" });
  const title = (await read(page)).elements.find(e => e.text === "Shape theatre");
  await send(page, { op: "select", ids: [title.id] });
  await click(page, 1094, 36);
  await click(page, 1207, 97);
  await click(page, 1022, 664);
  await expect.poll(async () => (await scenes(page)).triggers).toBe(4);
  const entry = (await scenes(page)).entries.find(e => e.id === title.id);
  expect(entry.targets).toEqual(frames);
  await send(page, { op: "toolbar", command: "Undo" });
  expect((await scenes(page)).triggers).toBe(3);
  expect((await read(page)).panel).toBe("Scenes");
});

test("the frame counter and Back stay on the path opened by the presenter", async ({ page }) => {
  await open(page);
  await page.keyboard.press("Escape");
  await expect.poll(async () => (await read(page)).panel).toBeNull();
  const { id } = await send(page, {
    op: "create", kind: "Frame", bounds: { min: { x: 0, y: 0 }, max: { x: 600, y: 400 } },
  });
  const deck = action => send(page, { op: "deck", action });
  const { slide } = await deck({ kind: "create", origin: { x: 900, y: 0 } });
  const second = await deck({ kind: "add", slide, placement: "right" });
  const start = index => send(page, { op: "toolbar", command: { BeginPresentation: index } });
  const check = (index, path) => expect.poll(async () => (await read(page)).presentation)
    .toMatchObject({ index, path });
  const board = [id, slide, second.slide];
  await start(0);
  await check(0, board);
  await page.keyboard.press("ArrowRight");
  await check(1, board);
  await page.keyboard.press("ArrowLeft");
  await check(0, board);
  await start(2);
  await check(2, board);
  await page.keyboard.press("Escape");
  await expect.poll(async () => (await read(page)).presentation.index).toBeNull();
  await start(1);
  await check(0, [slide, second.slide]);
});

test("a translucent outline on a colored slide survives theme changes", async ({ page }) => {
  await open(page);
  await page.keyboard.press("Escape");
  await expect.poll(async () => (await read(page)).panel).toBeNull();
  await send(page, { op: "settings", dark: false });
  await send(page, {
    op: "create", kind: "Frame", fill: 0xff87ceeb,
    bounds: { min: { x: 0, y: 0 }, max: { x: 600, y: 400 } },
  });
  const stroke = { color: 0x401b1e36, width: 12 };
  const { id } = await send(page, {
    op: "create", kind: "Rect", fill: 0xffffd700, stroke,
    bounds: { min: { x: 300, y: 100 }, max: { x: 500, y: 300 } },
  });
  await send(page, { op: "toolbar", command: { BeginPresentation: 0 } });
  // The left edge spans the viewport center. Sample its outer half over the sky.
  await expect.poll(() => pixel(page, 600, 420)).toEqual([135, 206, 235, 255]);
  const edge = await pixel(page, 676, 420);
  expect(edge[0]).toBeLessThan(130);
  expect(edge[2]).toBeGreaterThan(150);
  for (const dark of [true, false]) {
    await send(page, { op: "settings", dark });
    await expect.poll(() => pixel(page, 20, 420))
      .toEqual(dark ? [24, 26, 37, 255] : [247, 248, 251, 255]);
    expect(await pixel(page, 676, 420)).toEqual(edge);
    expect((await read(page)).elements.find(e => e.id === id).stroke).toEqual(stroke);
  }
});

test("build a spatial deck from scratch, rename, drag, loop and rehearse", async ({ page }) => {
  await open(page);
  await page.keyboard.press("Escape");
  await expect.poll(async () => (await read(page)).panel).toBeNull();
  await waitForFrame(page);
  const list = async () => (await send(page, { op: "presentations" })).presentations;
  await click(page, 1057, 36);
  await expect.poll(async () => (await read(page)).panel).toBe("Presentations");
  await click(page, 1285, 97);
  await expect.poll(async () => (await list()).length).toBe(1);
  await click(page, 1036, 341);
  await click(page, 1105, 341);
  const [deck] = await list();
  expect(deck.slides).toHaveLength(3);
  const original = (await read(page)).elements;
  await click(page, 1221, 169);
  await expect.poll(async () => (await read(page)).authoring.source_sections).toBe(3);
  await page.keyboard.press("Escape");
  await expect.poll(async () => (await read(page)).authoring.source_sections).toBeNull();
  await waitForFrame(page);
  await click(page, 1254, 169);
  await page.keyboard.press("ControlOrMeta+a");
  await page.keyboard.type("My journey");
  await page.keyboard.press("Enter");
  await expect.poll(async () => (await list())[0].name).toBe("My journey");
  expect((await read(page)).elements).toEqual(original);
  await click(page, 1169, 341);
  expect((await list())[0].infinite).toBe(true);
  await page.mouse.move(1100, 220);
  await page.mouse.down();
  await page.mouse.move(1070, 190, { steps: 10 });
  await page.mouse.up();
  await expect.poll(async () => (await list())[0].bounds.min.x).toBeLessThan(deck.bounds.min.x);
  await send(page, { op: "toolbar", command: "Undo" });
  expect((await list())[0].bounds).toEqual(deck.bounds);
  await click(page, 1313, 169);
  await expect.poll(async () => (await read(page)).presentation.index).toBe(0);
  await page.keyboard.press("ArrowRight");
  await expect.poll(async () => (await read(page)).presentation.index).toBe(1);
  await page.keyboard.press("ArrowRight");
  await expect.poll(async () => (await read(page)).presentation.parent).toBe(1);
  await page.keyboard.press("ArrowRight");
  await expect.poll(async () => (await read(page)).presentation.laps).toBe(1);
  await page.keyboard.press("Escape");
  await expect.poll(async () => (await read(page)).presentation.index).toBeNull();
  expect((await read(page)).panel).toBe("Presentations");
  const [first] = deck.slides;
  await send(page, { op: "set_script", id:first, source:"frame " + first + "\ncamera\nat 1200 1.2 15 0 0 linear shear 0.3" });
  await send(page, { op:"toolbar", command: {BeginPresentation:2} });
  await send(page, { op:"settings", reduced_motion:false });
  await send(page, { op:"navigate", direction:"next" });
  await expect.poll(async () => (await read(page)).presentation.animation?.frame).toBe(first);
  await expect.poll(async () => (await read(page)).presentation.shear).toBeCloseTo(0.3);
});

test("open a layer track directly, save its keyframes and retain the button script", async ({ page }) => {
  await open(page);
  const { frames } = await send(page, { op: "insert_template", template: "StageCues" });
  const button = (await read(page)).elements.find(e => e.text === "Close-up");
  await click(page, 1057, 36);
  await expect.poll(async () => (await read(page)).panel).toBe("Presentations");
  await click(page, 1118, 386);
  await click(page, 1101, 458);
  await expect.poll(async () => (await read(page)).selection).toEqual([button.id]);
  await click(page, 1184, 386);
  await click(page, 1100, 652);
  await expect.poll(async () => (await scenes(page)).entries.find(e => e.id === frames[0]).objects).toEqual([button.id]);
  expect((await read(page)).elements.find(e => e.id === button.id).script).toEqual(button.script);
});

test("a skewed presentation keeps live button hit areas and shared camera poses", async ({ page }) => {
  await open(page);
  const { frames } = await send(page, { op: "insert_template", template: "StageCues" });
  const spin = (await read(page)).elements.find(e => e.text === "Spin");
  const target = frames[0];
  const steps = [{target, zoom: 0.8, rotation: 12, shear: 0.45, translation:{x:0,y:0}, duration_ms:0}];
  await send(page,{op:"set_button",id:target,steps});
  await send(page,{op:"toolbar",command:{BeginPresentation:0}});
  await expect.poll(async () => (await read(page)).presentation.shear).toBeCloseTo(0.45);
  await expect(page).toHaveURL(/\/at\//);
  const {min,max} = spin.bounds;
  const {screen} = await send(page,{op:"hit_test",at:{x:(min.x+max.x)/2,y:(min.y+max.y)/2}});
  await page.mouse.move(screen.x, screen.y);
  await expect(page.locator("#e6paint_canvas")).toHaveCSS("cursor","pointer");
  const url = page.url();
  await click(page, screen.x, screen.y);
  await expect.poll(async () => (await read(page)).presentation.animation?.duration_ms).toBe(1550);
  await page.goto("about:blank");
  await open(page,url);
  await expect.poll(async () => (await read(page)).presentation.shear).toBeCloseTo(0.45);
});

test("create from the work area and reopen saved work on a phone", async ({page}) => {
  await open(page);
  const area = () => send(page, { op: "work_area" });
  await send(page, {op:"panel", tab:null});
  await click(page, 35, 805);
  await expect.poll(async () => (await read(page)).panel).toBe("WorkArea");
  await click(page, 1060, 128);
  await expect.poll(async () => (await area()).presentations.length).toBe(1);
  await click(page, 35, 805);
  await click(page, 1160, 128);
  await expect.poll(async () => (await read(page)).authoring.animation_editor?.id).toBe((await area()).animations[0].id);
  await page.keyboard.press("Escape");
  await expect.poll(async () => (await read(page)).authoring.animation_editor).toBeNull();
  await click(page, 35, 805);
  await click(page, 1240, 128);
  await expect.poll(async () => (await area()).shaders.length).toBe(1);
  const id = (await area()).shaders[0].id;
  await expect.poll(async () => (await read(page)).authoring.fill_editor).toBe(id);
  await page.keyboard.press("Escape");
  await expect.poll(async () => (await read(page)).authoring.fill_editor).toBeNull();
  await page.setViewportSize({width:390,height:745});
  await waitForFrame(page);
  await click(page, 48, 705);
  await expect.poll(async () => (await read(page)).panel).toBe("WorkArea");
  await click(page, 298, 363);
  await click(page, 307, 480);
  await expect.poll(async () => (await read(page)).authoring.fill_editor).toBe(id);
});

test("create a managed agile board from the work area and reopen its settings", async ({page}) => {
  await open(page);
  await send(page, { op: "panel", tab: null });
  await click(page, 35, 805);
  await click(page, 1070, 170);
  await click(page, 330, 630);
  const projects = async () => (await send(page, { op: "work_area" })).projects;
  await expect.poll(async () => (await projects()).length).toBe(1);
  const [{id}] = await projects();
  const project = () => send(page, { op: "get_project", id });
  expect((await project()).spec.content.board.cards.length).toBe(3);
  await click(page, 940, 91);
  await click(page, 315, 333);
  await click(page, 330, 670);
  await expect.poll(async () => (await project()).spec.content.board.cards.length).toBe(4);
});

test("drag a Mermaid edge and keep the bend through regeneration", async ({page}) => {
  await open(page);
  const spec = {name:"Demo", content:{kind:"mermaid",source:"flowchart LR\n A[Request] --> B{Ready?}\n B -->|Yes| C[Ship]"}};
  const {id,current,original} = await send(page,{op:"project",spec});
  const edge = Object.keys(current).find(k=>current[k].geometry.points.length);
  await waitForFrame(page);
  await page.mouse.move(476, 407);
  await page.mouse.down();
  await page.mouse.move(476, 530, {steps: 10});
  await page.mouse.up();
  const project = () => send(page,{op:"get_project",id});
  await expect.poll(async () => (await project()).current[edge].bend?.y).toBeGreaterThan(50);
  const edited = await project();
  expect(edited.original).toEqual(original);
  const after = await send(page,{op:"project",id,spec});
  expect(after.current[edge].bend).toEqual(edited.current[edge].bend);
});

test("the infinite zoom keeps round dots across the loop boundary", async ({ page }) => {
  await page.setViewportSize({width:980, height:660});
  await open(page);
  await send(page,{op:"panel",tab:null});
  await send(page,{op:"insert_template", template:"InfiniteZoom", present:true});
  const sample = async time_ms => {
    await send(page,{op:"toolbar",command:{Animation:{time_ms,playing:false}}});
    await waitForFrame(page);
    // Compare the top disc and its surrounding ring, clear of the transport.
    const image = await page.screenshot({clip:{x:470,y:107,width:40,height:40}});
    return page.evaluate(async data => {
      const bitmap = await createImageBitmap(await (await fetch("data:image/png;base64," + data)).blob());
      const ctx = new OffscreenCanvas(40,40).getContext("2d");
      ctx.drawImage(bitmap,0,0);
      bitmap.close();
      const p=ctx.getImageData(0,0,40,40).data;
      const yellow=[];
      for(let i=0;i<p.length;i+=4) yellow.push(p[i]>240 && p[i+1]>190 && p[i+2]<165);
      return yellow;
    },image.toString("base64"));
  };
  const start = await sample(0);
  expect(start.filter(Boolean).length).toBeGreaterThan(650);
  const end = await sample(6600);
  expect(end.filter((value,i)=>value!==start[i]).length).toBeLessThan(12);
});

test("Mandelbrot demo opens the complete source and returns to playback", async ({ page }) => {
  await open(page, "/#demo/mandelbrot/iris/slide/1");
  const source = await send(page, {op:"get_source"});
  expect(source.slides).toHaveLength(1);
  expect(source.slides[0].source).toContain("fn mandelbrot(c: vec2f)");
  await send(page, {op:"toolbar", command:{ViewSource:null}});
  await expect.poll(async () => (await read(page)).authoring.source_sections).toBe(1);
  await waitForFrame(page);
  await page.keyboard.press("Escape");
  await expect.poll(async () => (await read(page)).authoring.source_sections).toBeNull();
  expect((await read(page)).presentation.index).toBe(0);
});

test("code navigator shows workspace scenes and the shader's separate target", async ({page}) => {
  await open(page);
  const a = await send(page,{op:"insert_template", template:"LinkedAnimation"});
  const b = await send(page,{op:"insert_template", template:"Mandelbrot"});
  const {entries} = await send(page,{op:"get_workspace_source"});
  const scenes = entries.filter(e => e.attachment.kind === "Scene");
  expect(scenes.map(e => e.attachment.owner)).toEqual(expect.arrayContaining([...a.frames, ...b.frames]));
  const shader = entries.find(e => e.attachment.owner === b.frames[0] && e.attachment.kind === "Shader");
  expect(shader.source).toContain("fn mandelbrot(");
  expect(shader.attachment.target).not.toBe(shader.attachment.owner);
  await send(page, {op:"toolbar",command:"WorkspaceSource"});
  await expect.poll(async () => (await read(page)).authoring.source_sections).toBe(entries.length);
  await waitForFrame(page);
  await page.keyboard.press("Escape");
  await expect.poll(async () => (await read(page)).authoring.source_sections).toBeNull();
});
