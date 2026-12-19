const { test, expect } = require("@playwright/test");
const { collector, waitPainted, waitForFrame } = require("./helpers");

test.use({
  viewport: { width: 1360, height: 840 },
  launchOptions: { headless: false, args: ["--force-device-scale-factor=1"] },
});

const send = (page, body) => page.evaluate(cmd => window.e6paint.command(cmd), body);
const read = page => send(page, {op: "read"});
const hash = page => new URL(page.url()).hash;
async function open(page, url) {
  const lines = collector(page);
  await page.goto(url);
  await waitPainted(page, lines);
  await waitForFrame(page);
}

test("a fresh browser rebuilds the addressed demo object and slide without earlier insertions", async ({ page, browser }) => {
  await open(page, "/?demo=1&source=tests");
  await send(page, {op:"settings", reduced_motion:true});
  await send(page, {op:"insert_template", template:"Kanban"});
  await send(page, {op:"insert_template", template:"Retrospective", scheme:"Citrus"});
  const card = (await read(page)).elements.find(e => e.text === "Mina to host a pilot");
  await send(page, {op:"select", ids:[card.id]});
  await expect.poll(() => hash(page)).toMatch(/^#demo\/retrospective\/citrus\/element\/\d+$/);
  const guest = await browser.newPage();
  try {
    await open(guest, page.url());
    const copy = await read(guest);
    expect(copy.elements.find(e => e.id === copy.selection[0]).text).toBe(card.text);
    expect(copy.elements.some(e => e.text === "Delivery board")).toBe(false);
    await send(page, {op:"insert_template", template:"UltraZoom", scheme:"Coast", present:true});
    await send(page, {op:"navigate", direction:"next"});
    await send(page, {op:"navigate", direction:"next"});
    const count = (await read(page)).elements.length;
    await expect.poll(() => hash(page)).toBe("#demo/ultrazoom/coast/slide/3");
    expect(new URL(page.url()).searchParams.get("source")).toBe("tests");
    await page.goBack();
    await expect.poll(async () => (await read(page)).presentation.index).toBe(1);
    await page.goForward();
    await expect.poll(async () => (await read(page)).presentation.index).toBe(2);
    expect((await read(page)).elements.length).toBe(count);
    await send(page, {op:"pan",delta:{x:84,y:-21}});
    await expect.poll(() => hash(page)).toContain("/slide/3/at/");
    await guest.goto("about:blank");
    await open(guest,page.url());
    const slide = await read(guest);
    expect(slide.presentation.index).toBe(2);
    expect(slide.presentation.rotation).toBeCloseTo(12,2);
    expect(slide.presentation.playing).toBe(false);
    await send(page,{op:"toolbar",command:"Overview"});
    await expect.poll(() => hash(page)).toBe("#demo/ultrazoom/coast/overview/3");
    await send(page,{op:"toolbar",command:"BackToMain"});
    await expect.poll(() => hash(page)).toBe("#demo/gallery/all/coast");
  } finally { await guest.close(); }
});

test("room links preserve access and open the correct frame after initial sync", async ({page,context}) => {
  await page.addInitScript(() => { navigator.clipboard.writeText = async () => {}; });
  await open(page, "/");
  await send(page,{op:"settings",reduced_motion:true});
  await send(page,{op:"toolbar",command:"ShareEdit"});
  await expect.poll(async () => (await read(page)).room?.can_share_view).toBe(true);
  await send(page,{op:"toolbar",command:{BeginPresentation:1}});
  const path = (await read(page)).presentation.path;
  const {url} = await send(page,{op:"room_link",view:true});
  expect(new URL(url).hash).toBe("#board/slide/"+path[1]);
  const guest=await context.newPage();
  await open(guest,url);
  await expect.poll(async () => (await read(guest)).presentation.index).toBe(1);
  expect((await read(guest)).room.read_only).toBe(true);
  await send(guest,{op:"navigate",direction:"next"});
  await expect.poll(() => hash(guest)).toBe("#board/slide/"+path[2]);
  expect(new URL(guest.url()).search === new URL(url).search).toBe(true);
});

test("a local reload preserves its link without replacing saved work with a demo", async ({page})=>{
  await open(page,"/");
  await send(page,{op:"rename",title:"Local working copy"});
  await send(page,{op:"select",ids:[5]});
  await expect.poll(()=>hash(page)).toBe("#demo/welcome/element/5");
  await page.reload();
  await page.waitForFunction(()=>window.e6paint?.command);
  const restored=await read(page);
  expect(restored.title).toBe("Local working copy");
  expect(restored.selection).toEqual([5]);
  expect(hash(page)).toBe("#demo/welcome/element/5");
});

test("rehearse a draft, keep editing, save the button and author a nested slide", async ({ page }) => {
  await open(page, "/?demo=1");
  const click = async (x,y) => {
    await page.mouse.move(x, y, {steps: 4});
    await waitForFrame(page);
    await page.mouse.down();
    await waitForFrame(page);
    await page.mouse.up();
    await waitForFrame(page);
  };
  await send(page, {op:"settings", reduced_motion:true});
  await send(page, {op:"insert_template", template:"Pitch", scheme:"Midnight"});
  const source = (await read(page)).elements.find(e => e.button.length);
  const saved = async () => (await read(page)).elements.find(e => e.id === source.id).button;
  await send(page, {op:"select", ids:[source.id]});
  await expect.poll(() => hash(page)).toContain("/element/");
  await waitForFrame(page);
  await click(959,92); // Camera moves
  await waitForFrame(page);
  await click(328,612); // Duplicate move
  await click(717,587); // Linear
  await page.mouse.move(897,270);
  await waitForFrame(page);
  await page.mouse.down();
  await waitForFrame(page);
  await page.mouse.move(870,342,{steps:16});
  await waitForFrame(page);
  await page.mouse.up();
  await click(290,661); // Preview
  await expect.poll(async () => (await read(page)).presentation.scripted_history).toBe(3);
  expect(await saved()).toEqual(source.button);
  await page.keyboard.press("Escape");
  await expect.poll(() => hash(page)).toContain("/element/");
  await waitForFrame(page);
  await click(400,613); // Move later
  await click(1022,664); // Save
  await expect.poll(async () => (await saved()).length).toBe(3);
  const stop = (await saved())[2];
  expect(stop.easing).toBe("Linear");
  expect(stop.rotation).toBeLessThan(-5);
  expect(stop.zoom).toBeGreaterThan(1.5);
  await send(page,{op:"activate_button",id:source.id});
  expect((await read(page)).presentation.rotation).toBeCloseTo(stop.rotation,3);
  await send(page,{op:"toolbar",command:"ExitPresentation"});
  const {frames} = await send(page,{op:"insert_template", template:"UltraZoom"});
  await send(page,{op:"select",ids:[frames[2]]});
  await expect.poll(() => hash(page)).toContain(`/element/${frames[2]}`);
  await waitForFrame(page);
  await click(940,92);
  await waitForFrame(page);
  await click(844,383); // Set a new center
  await click(1022,664);
  const slideTrack = async () => (await read(page)).elements.find(e => e.id === frames[2]).button;
  await expect.poll(async () => (await slideTrack()).length).toBe(1);
  const [move] = await slideTrack();
  expect(move.target).toBe(frames[2]);
  expect(move.translation.x).toBeGreaterThan(0);
  await send(page,{op:"toolbar",command:"Present"});
  await expect.poll(() => hash(page)).toBe(`#board/slide/${frames[2]}`);
  await expect.poll(async () => (await read(page)).authoring.copy_saving).toBe(false);
  const reload = collector(page);
  await page.reload();
  await waitPainted(page, reload);
  await waitForFrame(page);
  expect((await read(page)).presentation.path[2]).toBe(frames[2]);
  expect(await slideTrack()).toEqual([move]);
});
