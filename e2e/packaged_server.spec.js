const { test, expect } = require("@playwright/test");
const { collector, waitPainted, waitBoardReady } = require("./helpers");

const token = process.env.E6PAINT_PACKAGED_E2E_TOKEN;
test.skip(!token, "Requires the packaged server in browser-board mode");
test.use({ launchOptions: { args: ["--use-gl=angle", "--use-angle=swiftshader"] } });

test("the packaged website attaches room automation on the same origin", async ({
  page, context, request,
}) => {
  const created = await request.post("/rooms");
  expect(created.ok()).toBe(true);
  const room = await created.json();
  const url = `/?room=${room.room_id}&token=${room.token}`;
  const logs = collector(page);
  await page.goto(url);
  await waitPainted(page, logs);
  await waitBoardReady(page, (board) => Boolean(board?.room?.peer));

  const headers = { Authorization: `Bearer ${token}` };
  const command = (data) => request.post("/api/v1/command", { headers, data });
  expect((await command({ op: "read" })).status()).toBe(422);
  await expect(page.evaluate(() => window.e6paint.attachHosted("wrong-token"))).rejects.toThrow();
  await page.evaluate(async (secret) => {
    window.detachPackagedServer = await window.e6paint.attachHosted(secret);
  }, token);
  expect((await request.post("/api/v1/command", { data: { op: "read" } })).status()).toBe(401);
  const change = await command({ op: "rename", title: "From the packaged API" });
  expect(change.ok(), await change.text()).toBe(true);
  const peer = await context.newPage();
  await peer.goto(url);
  await waitPainted(peer, collector(peer));
  await waitBoardReady(peer, (board) => board?.title === "From the packaged API");

  await page.evaluate(() => window.detachPackagedServer());
  await expect.poll(async () => (await command({ op: "read" })).status()).toBe(422);
});
