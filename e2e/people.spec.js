const { expect, test } = require("@playwright/test");
const { collector, waitPainted } = require("./helpers");

const command = (page, request) =>
  page.evaluate(body => window.e6paint.command(body), request);
const room = async page => (await command(page, { op: "read" })).room;
const invite = async (page, role) =>
  (await command(page, { op: "room_invite", role })).url;

test("people, pointers and invitations respect the four room roles", async ({ page, browser }) => {
  const messages = collector(page);
  await page.goto("/");
  await waitPainted(page, messages);
  await command(page, { op: "reset_local", confirm: true });
  await command(page, { op: "rename", title: "Shared design" });
  await command(page, { op: "room_profile", name: "Ada" });
  await page.evaluate(() => { navigator.clipboard.writeText = async () => {}; });
  await command(page, { op: "toolbar", command: "ShareEdit" });
  await expect(page).toHaveURL(/[?&]manage=1/);
  expect(new URL(page.url()).searchParams.has("token")).toBe(false);
  await expect.poll(async () => (await room(page))?.role).toBe("owner");

  const links = {};
  for (const role of ["viewer", "editor", "admin"]) links[role] = await invite(page, role);
  const urls = Object.values(links).map(link => new URL(link));
  expect(new Set(urls.map(url => url.searchParams.get("token"))).size).toBe(3);
  expect(new Set(urls.map(url => url.searchParams.get("room"))).size).toBe(1);
  await expect(invite(page, "owner")).rejects.toThrow("Choose viewer, editor or admin");

  const profiles = [];
  const join = async (role, name) => {
    const profile = await browser.newContext();
    profiles.push(profile);
    const peer = await profile.newPage();
    const logs = collector(peer);
    await peer.goto(links[role]);
    await waitPainted(peer, logs);
    await expect.poll(async () => {
      try { return (await room(peer))?.role; }
      catch { return undefined; }
    }).toBe(role);
    await command(peer, { op: "room_profile", name });
    return peer;
  };
  try {
    const viewer = await join("viewer", "Lin");
    const editor = await join("editor", "Mira");
    const admin = await join("admin", "Sol");
    await expect.poll(async () => (await room(page)).participants.map(person => [person.name, person.role]).sort())
      .toEqual([["Ada", "owner"], ["Lin", "viewer"], ["Mira", "editor"], ["Sol", "admin"]]);
    expect((await room(page)).pointers).toEqual([]);
    await expect(command(viewer, { op: "rename", title: "Viewer change" }))
      .rejects.toThrow("Read-only board");
    await expect(invite(editor, "viewer")).rejects.toThrow("Your role cannot share that link");
    await expect(invite(admin, "admin")).rejects.toThrow("Your role cannot share that link");
    expect(await invite(admin, "viewer")).toBe(links.viewer);
    expect(await invite(admin, "editor")).toBe(links.editor);
    expect((await room(viewer)).owner_name).toBe("Ada");

    await command(editor, { op: "rename", title: "Shared revision" });
    await expect.poll(async () => (await command(viewer, { op: "read" })).title).toBe("Shared revision");
    await editor.mouse.move(450, 320, { steps: 4 });
    const pointer = async () => (await room(page)).pointers.find(value => value.name === "Mira");
    await expect.poll(pointer).toBeTruthy();
    const { peer, at } = await pointer();
    await command(page, { op: "room_locate", peer });
    const { view } = await command(page, { op: "read" });
    expect(view.center.x).toBeCloseTo(at.x, 3);
    expect(view.center.y).toBeCloseTo(at.y, 3);
    await editor.close();
    await expect.poll(async () => (await room(page)).participants.some(person => person.peer === peer)).toBe(false);
    expect(await pointer()).toBeUndefined();

    const ownerAddress = page.url();
    await page.goto("about:blank");
    await expect.poll(async () => (await room(admin)).participants.some(person => person.role === "owner"))
      .toBe(false);
    const newViewer = await join("viewer", "Jo");
    expect((await room(newViewer)).owner_name).toBe("Ada");
    await page.goto(ownerAddress);
    await expect.poll(async () => {
      try { return (await room(page))?.role; }
      catch { return undefined; }
    }).toBe("owner");
    expect((await room(page)).display_name).toBe("Ada");
    expect(await invite(page, "admin")).toBe(links.admin);
  } finally {
    for (const profile of profiles) await profile.close();
  }
});
