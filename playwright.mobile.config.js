// Chrome and Firefox with a high-density touch viewport. Firefox does not
// implement Playwright's isMobile switch. Both run the same touch journeys.
module.exports = {
  testDir: "e2e",
  testMatch: ["**/*.mobile.js", "**/board_files.spec.js"],
  timeout: 240_000,
  workers: 1,
  use: {
    baseURL: "http://127.0.0.1:4180",
    viewport: { width: 360, height: 780 },
    deviceScaleFactor: 2,
    hasTouch: true,
    headless: false,
    screenshot: "only-on-failure",
  },
  projects: [
    { name: "Chrome", use: { browserName: "chromium", channel: "chrome", isMobile: true } },
    { name: "Firefox", use: { browserName: "firefox" } },
  ],
  webServer: {
    command: "NO_COLOR=true trunk serve --release --port 4180",
    cwd: "crates/app",
    url: "http://127.0.0.1:4180",
    timeout: 600_000,
  },
};
