const { test, expect } = require("@playwright/test");
const { collector, waitPainted, waitBoardReady, waitForFrame } = require("./helpers");

test.use({
  viewport: { width: 1360, height: 840 },
  launchOptions: { headless: false, args: ["--force-device-scale-factor=1"] },
});

const send = (page, request) => page.evaluate(cmd => window.e6paint.command(cmd), request);
const toolbar = (page, command) => send(page, { op: "toolbar", command });
const status = async page => (await send(page, {op:"read"})).projection;
const seek = (page, time_ms) => toolbar(page, {Animation:{time_ms, playing:false}});

async function start(page) {
  const consoleLines = collector(page);
  await page.goto("/?demo=1");
  await waitPainted(page, consoleLines);
  await waitBoardReady(page);
  await send(page, {op:"settings", reduced_motion:true});
  await send(page, {op:"insert_template", template:"LaunchSequence", present:true});
  await seek(page, 51000);
  await waitForFrame(page);
}

async function sample(canvas) {
  return canvas.evaluate(el => {
    const g = el.getContext("2d");
    return [0.12,0.28,0.5,0.7].map(x =>
      Array.from(g.getImageData(el.width*x, el.height*0.42, 1, 1).data));
  });
}

test("project a slide, seek on the presenter and leave without showing the editor", async ({page}) => {
  await start(page);
  await page.mouse.click(518, 801, {delay:80});
  await expect(page.getByRole("dialog")).toBeVisible();
  const windowOpened = page.waitForEvent("popup");
  await page.getByRole("button", {name:/Audience window/}).click();
  const tv = await windowOpened;
  await expect(tv.locator("figcaption")).toContainText("Eight engines");
  await expect.poll(() => status(page)).toBe("window");
  const canvas = tv.locator("canvas");
  const before = await sample(canvas);
  await seek(page, 0);
  await expect(tv.locator("figcaption")).toBeEmpty();
  expect(await sample(canvas)).not.toEqual(before);
  await tv.keyboard.press("f");
  await expect.poll(() => tv.evaluate(() => !!document.fullscreenElement)).toBe(true);
  await tv.keyboard.press("f");
  await expect.poll(() => tv.evaluate(() => !!document.fullscreenElement)).toBe(false);
  await toolbar(page,"ExitPresentation");
  await expect.poll(() => tv.isClosed()).toBe(true);
  await expect.poll(() => status(page)).toBe("off");
});

test("project from the board and recover from blocked and closed windows", async ({page}) => {
  await start(page);
  await toolbar(page,"ExitPresentation");
  await waitForFrame(page);
  await page.mouse.click(1020,36,{delay:80});
  await expect(page.getByRole("dialog")).toBeVisible();
  await page.evaluate(() => { window.savedOpen = window.open; window.open = () => null; });
  const button = page.getByRole("button", {name:/Audience window/});
  await button.click();
  await expect(page.locator("#projection [role=status]")).toContainText("Allow pop-ups");
  await page.evaluate(() => {window.open = window.savedOpen;});
  const windowOpened = page.waitForEvent("popup");
  await button.click();
  const tv = await windowOpened;
  await expect.poll(() => status(page)).toBe("window");
  await tv.close();
  await expect.poll(() => status(page)).toBe("off");
});

// Only discovery and the physical transport are simulated. Exercise the
// shipped receiver page, JPEG encoder, packet boundaries and acknowledgements.
test("a device receives pixels and captions, then stops on command", async ({page}) => {
  await page.addInitScript(() => {
    if (window === window.top) {
      window.PresentationRequest = class {
        constructor(url) { this.url = url; }
        async start() {
          const channel = new MessageChannel();
          const sender = channel.port1;
          sender.state = "connected";
          sender.send = data => {
            if (typeof data !== "string") {
              if (data.byteLength > 32768) throw new Error("Packet too large");
              window.chunks = (window.chunks || 0) + 1;
            }
            sender.postMessage(data);
          };
          sender.terminate = () => { sender.close(); window.ended = true; };
          const frame = document.createElement("iframe");
          frame.onload = () => frame.contentWindow.postMessage("connect", location.origin, [channel.port2]);
          frame.src = this.url;
          frame.hidden = true;
          document.body.append(frame);
          return sender;
        }
      };
    } else {
      const connectionList = new Promise(resolve => {
        window.addEventListener("message", event => {
          if (event.data !== "connect" || event.source !== window.parent) return;
          const link = event.ports[0];
          link.state = "connected";
          link.send = data => link.postMessage(data);
          resolve({connections:[link]});
        });
      });
      Object.defineProperty(navigator, "presentation", {value:{
        receiver:{connectionList},
      }});
    }
  });
  await start(page);
  await page.evaluate(() => {
    const projection = window.e6Projection;
    const {ready, publish} = projection;
    window.readyFrames = 0;
    window.projectedFrames = 0;
    projection.ready = (...args) => {
      const session = ready(...args);
      if (session) window.readyFrames += 1;
      return session;
    };
    projection.publish = (...args) => {
      window.projectedFrames += 1;
      return publish(...args);
    };
  });
  expect(await send(page, {op:"projection", action:"choose"})).toEqual({projection:"choosing"});
  await page.getByRole("button", {name:/TV or projector/}).click();
  const receiver = page.frameLocator("iframe");
  await expect(receiver.locator("figcaption")).toContainText("Eight engines");
  await expect.poll(() => status(page)).toBe("device");
  const before = await sample(receiver.locator("canvas"));
  expect(await page.evaluate(() => window.chunks)).toBeGreaterThan(1);
  expect(await receiver.locator("canvas").evaluate(canvas => canvas.width)).toBeLessThanOrEqual(1360);
  const counts = await page.evaluate(() => ({ready:window.readyFrames, sent:window.projectedFrames}));
  await expect.poll(() => page.evaluate(() => window.readyFrames)).toBeGreaterThan(counts.ready + 2);
  expect(await page.evaluate(() => window.projectedFrames)).toBe(counts.sent);
  // Suspend editor paints exactly as a hidden tab does. The sender must
  // still advance the actual clock and respond to transport commands.
  await page.evaluate(() => {
    // Model throttled background timers as well as suspended animation frames.
    window.savedTimer = window.setTimeout;
    window.setTimeout = (fn, delay, ...args) =>
      window.savedTimer(fn, Math.max(delay, 60000), ...args);
    Object.defineProperty(document, "hidden", {configurable:true, value:true});
    document.dispatchEvent(new Event("visibilitychange"));
  });
  await send(page, {op:"settings", reduced_motion:false});
  await toolbar(page, {Animation:{time_ms:51000, playing:true}});
  await expect.poll(async () => (await send(page, {op:"read"})).presentation.animation.time_ms)
    .toBeGreaterThan(51500);
  await seek(page, 88000);
  await expect(receiver.locator("figcaption")).toContainText("supersonic");
  expect(await sample(receiver.locator("canvas"))).not.toEqual(before);
  await page.evaluate(() => {
    window.setTimeout = window.savedTimer;
    delete document.hidden;
    document.dispatchEvent(new Event("visibilitychange"));
  });
  await waitForFrame(page);
  expect((await send(page, {op:"read"})).presentation.animation.time_ms).toBe(88000);
  expect(await send(page, {op:"projection", action:"status"})).toEqual({projection:"device"});
  expect(await send(page, {op:"projection", action:"stop"})).toEqual({projection:"off"});
  await expect.poll(() => status(page)).toBe("off");
  expect(await page.evaluate(() => window.ended)).toBe(true);
});

test("the board still opens when the display picker fails to load", async ({page}) => {
  await page.route("**/display/controller.js", route => route.abort());
  await start(page);
  expect(await status(page)).toBe("unavailable");
  await expect(toolbar(page, "Project")).rejects.toThrow(/display picker failed to load/);
  await seek(page, 0);
  expect((await send(page, {op:"read"})).presentation.animation.cue).toBe("Crew access");
});

test("an unavailable TV leaves a usable window choice and Escape keeps the slide", async ({page}) => {
  await page.addInitScript(() => {
    window.PresentationRequest = class {
      async start() { throw new DOMException("Unavailable", "NotFoundError"); }
    };
  });
  await start(page);
  await page.setViewportSize({width:390,height:770});
  await toolbar(page,"Project");
  await page.getByRole("button", {name:/TV or projector/}).click();
  await expect(page.locator("#projection [role=status]")).toContainText("No compatible display");
  await expect(page.getByRole("button", {name:/Audience window/})).toBeInViewport();
  await page.keyboard.press("Escape");
  await expect.poll(() => status(page)).toBe("off");
  expect((await send(page, {op:"read"})).presentation.index).toBe(0);
});

test("background projection includes render time and skips missed deadlines", () => {
  const vm = require("node:vm");
  const source = require("node:fs").readFileSync(
    require.resolve("../crates/app/static/display/clock.js"), "utf8");
  let now = 0;
  let ticks = 0;
  const timers = [];
  const self = { postMessage: () => ticks++ };
  vm.runInNewContext(source, {
    self, performance: { now: () => now },
    setTimeout: (callback, delay) => timers.push({callback, delay}),
  });
  for (const [work, wait] of [[17, 33], [37, 13], [800, 0], [3, 47]]) {
    now += work;
    self.onmessage({data:50});
    expect(timers).toHaveLength(1);
    const timer = timers.shift();
    expect(timer.delay).toBe(wait);
    now += timer.delay;
    timer.callback();
  }
  expect(ticks).toBe(5);
});

test("a slow audience window reduces resolution and recovers without stale frames", async ({page}) => {
  await page.goto("/display/receiver.html");
  await page.evaluate(() => {
    const base = document.createElement("base");
    base.href = location.origin + "/";
    document.head.prepend(base);
    const open = window.open.bind(window);
    window.open = (...args) => {
      window.testAudience = open(...args);
      return window.testAudience;
    };
  });
  await page.addScriptTag({url:"/display/controller.js"});
  const popup = page.waitForEvent("popup");
  await page.evaluate(() => window.e6Projection.choose(false, false));
  await page.getByRole("button", {name:/Audience window/}).click();
  const tv = await popup;
  await expect.poll(() => page.evaluate(() => window.e6Projection.state())).toBe("window");
  const widths = await page.evaluate(async () => {
    let now = 100;
    const projector = window.e6Projection;
    Object.defineProperty(performance, "now", {configurable:true, value:() => now});
    const widths = [];
    const output = window.testAudience.document.querySelector("canvas");
    for (let i = 0; i < 49; i++) {
      if (!projector.ready(false)) throw new Error("Frame unexpectedly blocked");
      now += i < 3 ? 70 : 5;
      const svg = '<svg xmlns="http://www.w3.org/2000/svg" width="2000" height="1000" viewBox="0 0 2000 1000"><rect width="100%" height="100%"/></svg>';
      await projector.publish(svg, String(i));
      widths.push(output.width);
      now += 45;
    }
    delete performance.now;
    return widths;
  });
  expect(widths.slice(0,4)).toEqual([2000,2000,2000,1600]);
  expect(widths.at(-1)).toBe(2000);
  await expect(tv.locator("figcaption")).toHaveText("48");
  await page.evaluate(() => window.e6Projection.stop());
});
